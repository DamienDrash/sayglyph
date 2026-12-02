//! Resource use of the running process: resident memory, threads and open
//! file descriptors, for the soak test (`examples/soak.rs`) and diagnostics.
//! macOS reads them with `proc_pidinfo`, Linux from `/proc/self`. Not a
//! stable interface.

use anyhow::Result;

/// One reading of the process's resource use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    /// Resident set size in bytes.
    pub rss: u64,
    /// Memory the process is charged for, in bytes: the physical footprint
    /// on macOS (what Activity Monitor shows; unlike the resident size it
    /// does not drop when the system compresses pages), the anonymous
    /// resident memory (`RssAnon`) on Linux. The better measure for leaks.
    pub footprint: u64,
    pub threads: u32,
    /// Open file descriptors (handles on Windows are not counted).
    pub fds: u32,
}

/// Reads the current process's resource use.
pub fn current() -> Result<Usage> {
    of(std::process::id())
}

/// Reads the resource use of process `pid` (of the same user).
pub fn of(pid: u32) -> Result<Usage> {
    imp::of(pid)
}

/// Process ids of the current process's children (the model host).
pub fn children() -> Vec<u32> {
    imp::children()
}

#[cfg(target_os = "macos")]
mod imp {
    use anyhow::{Result, bail};

    pub fn of(pid: u32) -> Result<super::Usage> {
        let pid = pid as libc::c_int;
        // SAFETY: proc_pidinfo writes at most `size` bytes into the buffer.
        let task = unsafe {
            let mut info: libc::proc_taskinfo = std::mem::zeroed();
            let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
            let n =
                libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, (&raw mut info).cast(), size);
            if n != size {
                bail!("proc_pidinfo(PROC_PIDTASKINFO) failed");
            }
            info
        };
        Ok(super::Usage {
            rss: task.pti_resident_size,
            footprint: footprint(pid)?,
            threads: task.pti_threadnum.max(0) as u32,
            fds: fd_count(pid)?,
        })
    }

    pub fn children() -> Vec<u32> {
        let mut pids = vec![0 as libc::c_int; 64];
        let bytes = (pids.len() * std::mem::size_of::<libc::c_int>()) as libc::c_int;
        // SAFETY: the buffer holds `bytes` bytes.
        let n = unsafe {
            libc::proc_listchildpids(
                std::process::id() as libc::c_int,
                pids.as_mut_ptr().cast(),
                bytes,
            )
        };
        // The count is in entries on current macOS; never more than fit.
        let n = (n.max(0) as usize).min(pids.len());
        pids[..n]
            .iter()
            .filter(|&&p| p > 0)
            .map(|&p| p as u32)
            .collect()
    }

    fn footprint(pid: libc::c_int) -> Result<u64> {
        // SAFETY: the buffer is a rusage_info_v2, the flavour asks for one.
        unsafe {
            let mut info: libc::rusage_info_v2 = std::mem::zeroed();
            let r = libc::proc_pid_rusage(
                pid,
                libc::RUSAGE_INFO_V2,
                (&raw mut info).cast::<libc::rusage_info_t>(),
            );
            if r != 0 {
                bail!("proc_pid_rusage failed");
            }
            Ok(info.ri_phys_footprint)
        }
    }

    fn fd_count(pid: libc::c_int) -> Result<u32> {
        let item = std::mem::size_of::<libc::proc_fdinfo>();
        // Room for more descriptors than there are, so the list is complete.
        let mut cap = 256usize;
        loop {
            let mut buf: Vec<libc::proc_fdinfo> = Vec::with_capacity(cap);
            let bytes = (cap * item) as libc::c_int;
            // SAFETY: the buffer has room for `cap` entries.
            let n = unsafe {
                libc::proc_pidinfo(
                    pid,
                    libc::PROC_PIDLISTFDS,
                    0,
                    buf.as_mut_ptr().cast(),
                    bytes,
                )
            };
            if n <= 0 {
                bail!("proc_pidinfo(PROC_PIDLISTFDS) failed");
            }
            let count = n as usize / item;
            if count < cap {
                return Ok(count as u32);
            }
            cap *= 4;
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use anyhow::{Context, Result};

    pub fn of(pid: u32) -> Result<super::Usage> {
        let dir = format!("/proc/{pid}");
        let status = std::fs::read_to_string(format!("{dir}/status")).context("/proc status")?;
        let (rss, footprint, threads) = super::parse_linux_status(&status);
        let mut fds = std::fs::read_dir(format!("{dir}/fd"))
            .context("/proc fd")?
            .count() as u32;
        // The directory listing itself holds one descriptor while it runs.
        if pid == std::process::id() {
            fds = fds.saturating_sub(1);
        }
        Ok(super::Usage {
            rss,
            footprint,
            threads,
            fds,
        })
    }

    pub fn children() -> Vec<u32> {
        let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
            return Vec::new();
        };
        tasks
            .flatten()
            .filter_map(|t| std::fs::read_to_string(t.path().join("children")).ok())
            .flat_map(|c| {
                c.split_whitespace()
                    .filter_map(|p| p.parse().ok())
                    .collect::<Vec<u32>>()
            })
            .collect()
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod imp {
    pub fn of(_pid: u32) -> anyhow::Result<super::Usage> {
        anyhow::bail!("resource use is measured on macOS and Linux only")
    }

    pub fn children() -> Vec<u32> {
        Vec::new()
    }
}

/// `VmRSS`, `RssAnon` (bytes) and `Threads` from the text of
/// `/proc/<pid>/status`.
pub fn parse_linux_status(status: &str) -> (u64, u64, u32) {
    let field = |name: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .and_then(|v| v.split_whitespace().next())
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
    };
    (
        field("VmRSS:") * 1024,
        field("RssAnon:") * 1024,
        field("Threads:") as u32,
    )
}

/// Least-squares slope of `y` over `x`: how much `y` grows per unit of `x`.
/// Zero for fewer than two points or when all `x` are equal.
pub fn slope(points: &[(f64, f64)]) -> f64 {
    let n = points.len() as f64;
    if points.len() < 2 {
        return 0.0;
    }
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (x, y) in points {
        num += (x - mx) * (y - my);
        den += (x - mx) * (x - mx);
    }
    if den == 0.0 { 0.0 } else { num / den }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_of_a_line_and_of_noise() {
        let line: Vec<_> = (0..10).map(|i| (i as f64, 3.0 * i as f64 + 7.0)).collect();
        assert!((slope(&line) - 3.0).abs() < 1e-9);
        let flat: Vec<_> = (0..10)
            .map(|i| (i as f64, if i % 2 == 0 { 5.0 } else { 6.0 }))
            .collect();
        assert!(slope(&flat).abs() < 0.2);
        assert_eq!(slope(&[]), 0.0);
        assert_eq!(slope(&[(1.0, 2.0)]), 0.0);
        assert_eq!(slope(&[(1.0, 2.0), (1.0, 9.0)]), 0.0);
    }

    #[test]
    fn parses_proc_status() {
        let text = "Name:\tsoak\nVmPeak:\t  9000 kB\nVmRSS:\t  1234 kB\nRssAnon:\t  1000 kB\nThreads:\t17\n";
        assert_eq!(parse_linux_status(text), (1234 * 1024, 1000 * 1024, 17));
        assert_eq!(parse_linux_status(""), (0, 0, 0));
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn measures_this_process() {
        let before = current().unwrap();
        assert!(before.rss > 0);
        assert!(before.footprint > 0);
        assert!(before.threads >= 1);
        assert!(before.fds >= 1, "{before:?}");
        // New descriptors and threads show up (with a margin: other tests
        // run in parallel and open and close their own).
        let exe = std::env::current_exe().unwrap();
        let files: Vec<_> = (0..64)
            .map(|_| std::fs::File::open(&exe).unwrap())
            .collect();
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
        let threads: Vec<_> = (0..16)
            .map(|_| {
                let rx = std::sync::Arc::clone(&rx);
                std::thread::spawn(move || {
                    let _ = rx.lock().unwrap().recv();
                })
            })
            .collect();
        let during = current().unwrap();
        assert!(during.fds >= before.fds + 32, "{before:?} {during:?}");
        assert!(
            during.threads >= before.threads + 8,
            "{before:?} {during:?}"
        );
        drop(tx);
        for t in threads {
            t.join().unwrap();
        }
        drop(files);
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn measures_a_child_process() {
        let mut child = std::process::Command::new("sleep")
            .arg("5")
            .spawn()
            .unwrap();
        let pid = child.id();
        assert!(children().contains(&pid), "{:?}", children());
        let u = of(pid).unwrap();
        assert!(u.rss > 0 && u.threads >= 1, "{u:?}");
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!children().contains(&pid));
        assert!(of(u32::MAX).is_err());
    }
}
