/// Windows: start child console processes without creating a console window.
/// Used for `java -version`, `reg query`, hooks, installers, etc.
#[cfg(windows)]
pub fn hide_console(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
pub fn hide_console(_cmd: &mut std::process::Command) {}
