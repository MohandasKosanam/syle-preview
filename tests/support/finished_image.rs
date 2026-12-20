use std::{
    fs, io,
    path::Path,
    thread,
    time::{Duration, Instant},
};

pub(super) fn remove_finished_image(exe: &Path) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match fs::remove_file(exe) {
            // Windows can briefly keep a completed executable mapped.
            Err(error) if error.raw_os_error() == Some(32) && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
}
