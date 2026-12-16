//! Bound host helpers even when a decoder or its subprocess doesn't poll a
//! cancellation flag. Keep the process-group leader unreaped until termination.
use anyhow::{Context, Result, bail, ensure};
use rustix::process::{Pid, Resource, Rlimit, Signal, getrlimit, kill_process_group, setrlimit};
use std::{
    io::Read,
    os::unix::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

pub fn limit_memory(mib: u64) -> Result<()> {
    for (resource, cap) in [(Resource::As, mib << 20), (Resource::Core, 0)] {
        let old = getrlimit(resource);
        let limit = Some(old.current.unwrap_or(cap).min(cap));
        setrlimit(
            resource,
            Rlimit {
                current: limit,
                maximum: limit,
            },
        )?;
    }
    Ok(())
}

struct Guard(Child, bool);
impl Drop for Guard {
    fn drop(&mut self) {
        if !self.1 {
            return;
        }
        if let Some(pid) = Pid::from_raw(self.0.id() as i32) {
            let _ = kill_process_group(pid, Signal::KILL);
        }
        let _ = self.0.wait();
    }
}

pub fn capture(
    command: &mut Command,
    mut cancel: impl FnMut() -> bool,
    timeout: Duration,
    limit: usize,
) -> Result<Vec<u8>> {
    ensure!(!cancel(), "cancelled");
    let start = Instant::now();
    let mut child = Guard(
        command
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("Cannot run {:?}", command.get_program()))?,
        true,
    );
    let output = child.0.stdout.take().unwrap();
    let overflow = AtomicBool::new(false);
    thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let mut buf = Vec::new();
            let result = output.take(limit as u64 + 1).read_to_end(&mut buf);
            overflow.store(buf.len() > limit || result.is_err(), Ordering::Release);
            result.map(|_| buf)
        });
        let mut running = child;
        loop {
            if cancel() {
                bail!("cancelled");
            }
            ensure!(start.elapsed() < timeout, "worker timed out");
            ensure!(
                !overflow.load(Ordering::Acquire),
                "worker output limit exceeded"
            );
            if reader.is_finished()
                && let Some(status) = running.0.try_wait()?
            {
                // try_wait reaped the leader: its PID is no longer ours.
                running.1 = false;
                ensure!(status.success(), "worker failed: {status}");
                let data = reader
                    .join()
                    .map_err(|_| anyhow::anyhow!("worker reader failed"))??;
                ensure!(data.len() <= limit, "worker output limit exceeded");
                return Ok(data);
            }
            thread::sleep(Duration::from_millis(25));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_child_output_timeout_and_cancellation() {
        let run = |cmd: &str, cancel: &dyn Fn() -> bool| {
            capture(
                Command::new("sh").args(["-c", cmd]),
                cancel,
                Duration::from_millis(300),
                8,
            )
        };
        let started = Instant::now();
        assert!(
            run("yes", &|| false)
                .unwrap_err()
                .to_string()
                .contains("output")
        );
        assert!(
            run("sleep 5", &|| false)
                .unwrap_err()
                .to_string()
                .contains("timed out")
        );
        let since = Instant::now();
        assert!(
            run("sleep 5", &|| since.elapsed() > Duration::from_millis(40))
                .unwrap_err()
                .to_string()
                .contains("cancelled")
        );
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
