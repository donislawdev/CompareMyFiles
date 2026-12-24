//! Ctrl+C while the program waits for a list from standard input.

use std::process::{Child, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::Duration;

use crate::support::{folder, program};

/// The program, waiting for a list that nobody types.
fn waiting(test: &str) -> Child {
    let folder = folder(test, &[("a.txt", b"x\n")]);
    let mut program = program(&folder, &["a.txt", "-"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // In a group of its own, or the signal would end the tests too.
        program.creation_flags(windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP);
    }
    let started = program.stdin(Stdio::piped()).stdout(Stdio::null()).spawn();
    let mut started = started.expect("it starts");
    // It has to get as far as waiting, and nothing it writes says when.
    sleep(Duration::from_millis(500));
    let ended = started.try_wait().expect("it can be asked");
    assert_eq!(ended, None, "it did not wait for the list");
    started
}

fn end(mut program: Child) -> ExitStatus {
    for _ in 0..100 {
        if let Some(status) = program.try_wait().expect("it can be asked") {
            return status;
        }
        sleep(Duration::from_millis(100));
    }
    // Then the test says that it ended in another way than it should.
    program.kill().expect("it is stopped");
    program.wait().expect("it ended")
}

/// The signal ends the program, and a shell makes 130 of it by itself.
#[cfg(unix)]
#[test]
fn ctrl_c_ends_the_program_by_its_signal() {
    use std::os::unix::process::ExitStatusExt;

    let program = waiting("interrupt");
    let id = program.id().to_string();
    let sent = std::process::Command::new("kill")
        .args(["-INT", &id])
        .status();
    assert!(sent.expect("kill starts").success());
    assert_eq!(end(program).signal(), Some(2));
}

/// Windows can send only Ctrl+Break to one group of programs. The program treats both alike.
#[cfg(windows)]
#[test]
#[expect(
    unsafe_code,
    reason = "nothing in the standard library presses the keys"
)]
fn ctrl_break_ends_the_program_with_the_code_of_ctrl_c() {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};

    let program = waiting("interrupt");
    // SAFETY: it takes two numbers and keeps nothing.
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, program.id()) };
    assert_ne!(sent, 0, "{}", std::io::Error::last_os_error());
    assert_eq!(end(program).code(), Some(130));
}
