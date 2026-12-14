use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DriveInfo {
    pub path: String,
    pub label: String,
    pub total_space: u64,
    pub free_space: u64,
}

pub fn list_drives() -> Vec<DriveInfo> {
    #[cfg(target_os = "windows")]
    {
        windows_drives()
    }
    #[cfg(target_os = "macos")]
    {
        macos_drives()
    }
    #[cfg(all(unix, not(any(target_os = "windows", target_os = "macos"))))]
    {
        linux_drives()
    }
}

fn statvfs_space(path: &str) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::ffi::CString;
        let c_path = CString::new(path).ok()?;
        unsafe {
            let mut stat: libc::statvfs = std::mem::zeroed();
            if libc::statvfs(c_path.as_ptr(), &mut stat) == 0 {
                let block = stat.f_frsize as u64;
                return Some((stat.f_blocks as u64 * block, stat.f_bavail as u64 * block));
            }
        }
        None
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// 系统内部挂载点，不是用户想看的“磁盘”：/boot（含 ESP）、/snap、/var/snap 等。
#[cfg(all(unix, not(any(target_os = "windows", target_os = "macos"))))]
fn is_internal_mount(mount: &str) -> bool {
    const PREFIXES: [&str; 8] = [
        "/boot",
        "/snap",
        "/var/snap",
        "/var/lib",
        "/run",
        "/proc",
        "/sys",
        "/dev",
    ];
    PREFIXES.iter().any(|p| {
        mount == *p
            || mount
                .strip_prefix(p)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// 设备 ID（st_dev），用于识别“同一个分区挂了多次”（bind mount、btrfs 子卷、
/// /dev/mapper/x 与 /dev/dm-0 之类不同写法）。
#[cfg(all(unix, not(any(target_os = "windows", target_os = "macos"))))]
fn device_id(path: &str) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).ok().map(|m| m.dev())
}

#[cfg(all(unix, not(any(target_os = "windows", target_os = "macos"))))]
fn linux_drives() -> Vec<DriveInfo> {
    let mut drives = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    // 根分区永远是第一块“磁盘”，并先占住它的设备 ID，
    // 这样其它挂载同一设备的 bind mount（如 snap 的 host-*）会被自动跳过。
    if let Some(id) = device_id("/") {
        seen_ids.insert(id);
    }
    if let Some((total, free)) = statvfs_space("/") {
        drives.push(DriveInfo {
            path: "/".into(),
            label: "System".into(),
            total_space: total,
            free_space: free,
        });
    }

    if let Ok(mounts) = std::fs::read_to_string("/proc/mounts") {
        for line in mounts.lines() {
            let mut parts = line.split_whitespace();
            let (Some(dev), Some(mount), Some(fs)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if mount == "/" || !dev.starts_with("/dev/") {
                continue;
            }
            // 伪文件系统、只读镜像、FUSE 挂载、loop 设备都不是磁盘
            if matches!(
                fs,
                "squashfs"
                    | "tmpfs"
                    | "devtmpfs"
                    | "overlay"
                    | "proc"
                    | "sysfs"
                    | "devpts"
                    | "cgroup2"
                    | "autofs"
                    | "nsfs"
                    | "binfmt_misc"
                    | "mqueue"
                    | "hugetlbfs"
                    | "debugfs"
                    | "tracefs"
                    | "configfs"
                    | "efivarfs"
                    | "pstore"
                    | "securityfs"
                    | "fusectl"
            ) || fs.starts_with("fuse")
            {
                continue;
            }
            if dev.starts_with("/dev/loop") || dev == "/dev/fuse" {
                continue;
            }
            if is_internal_mount(mount) {
                continue;
            }
            // 同一个设备只列一次（bind mount / 子卷 / 不同设备路径写法）
            if let Some(id) = device_id(mount) {
                if !seen_ids.insert(id) {
                    continue;
                }
            }
            if let Some((total, free)) = statvfs_space(mount) {
                if total == 0 {
                    continue;
                }
                let label = mount
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(mount)
                    .to_string();
                drives.push(DriveInfo {
                    path: mount.to_string(),
                    label,
                    total_space: total,
                    free_space: free,
                });
            }
        }
    }
    drives
}

#[cfg(target_os = "macos")]
fn macos_drives() -> Vec<DriveInfo> {
    let mut drives = Vec::new();
    if let Some((total, free)) = statvfs_space("/") {
        drives.push(DriveInfo {
            path: "/".into(),
            label: "Macintosh HD".into(),
            total_space: total,
            free_space: free,
        });
    }
    if let Ok(rd) = std::fs::read_dir("/Volumes") {
        for item in rd.flatten() {
            let path = item.path();
            let Some(path_str) = path.to_str() else {
                continue;
            };
            if let Some((total, free)) = statvfs_space(path_str) {
                drives.push(DriveInfo {
                    path: path_str.to_string(),
                    label: item.file_name().to_string_lossy().into_owned(),
                    total_space: total,
                    free_space: free,
                });
            }
        }
    }
    drives
}

#[cfg(target_os = "windows")]
fn windows_drives() -> Vec<DriveInfo> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const u16,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> i32;
    }

    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{}:\\", letter);
        let wide: Vec<u16> = std::ffi::OsStr::new(&root)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let (mut free, mut total, mut _total_free) = (0u64, 0u64, 0u64);
        let ok =
            unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut _total_free) };
        if ok != 0 {
            drives.push(DriveInfo {
                path: root.clone(),
                label: format!("{} 盘", letter),
                total_space: total,
                free_space: free,
            });
        }
    }
    drives
}

#[cfg(all(test, unix, not(any(target_os = "windows", target_os = "macos"))))]
mod tests {
    use super::*;

    #[test]
    fn drives_are_unique_and_not_system_mounts() {
        let drives = list_drives();
        for (i, d) in drives.iter().enumerate() {
            assert!(
                !is_internal_mount(&d.path),
                "internal mount leaked: {}",
                d.path
            );
            for other in &drives[i + 1..] {
                assert_ne!(d.path, other.path, "duplicate mount point");
                if let (Some(a), Some(b)) = (device_id(&d.path), device_id(&other.path)) {
                    assert_ne!(
                        a, b,
                        "same device listed twice: {} / {}",
                        d.path, other.path
                    );
                }
            }
        }
        assert_eq!(drives.first().map(|d| d.path.as_str()), Some("/"));
        for d in &drives {
            println!(
                "{} -> {} ({}/{} bytes)",
                d.label, d.path, d.free_space, d.total_space
            );
        }
    }
}
