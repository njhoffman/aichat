use anyhow::Context;

#[cfg(not(any(target_os = "android", target_os = "emscripten")))]
mod internal {
    use arboard::Clipboard;
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    pub fn set_text(text: &str) -> anyhow::Result<()> {
        // On Linux, try using xclip/xsel directly as they're more reliable
        // for CLI applications that exit immediately after setting clipboard
        #[cfg(target_os = "linux")]
        {
            if let Ok(()) = set_text_xclip(text) {
                return Ok(());
            }
        }

        // Fallback to arboard
        match Clipboard::new() {
            Ok(mut clipboard) => {
                clipboard.set_text(text)?;
                // On Linux with X11, we need to keep the clipboard instance alive
                // and give the X server time to process the clipboard update.
                // We leak the clipboard to prevent it from being dropped, which
                // would otherwise clear the clipboard when the program exits.
                #[cfg(target_os = "linux")]
                {
                    std::mem::forget(clipboard);
                    // Increased sleep to ensure clipboard persistence
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Ok(())
            }
            Err(_) => set_text_osc52(text),
        }
    }

    #[cfg(target_os = "linux")]
    fn set_text_xclip(text: &str) -> anyhow::Result<()> {
        use std::io::Write;
        use std::process::{Command, Stdio};

        // Try xclip first
        if let Ok(mut child) = Command::new("xclip")
            .arg("-selection")
            .arg("clipboard")
            .arg("-i")
            .stdin(Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(text.as_bytes())?;
                drop(stdin);
                child.wait()?;
                return Ok(());
            }
        }

        // Try xsel as fallback
        if let Ok(mut child) = Command::new("xsel")
            .arg("--clipboard")
            .arg("--input")
            .stdin(Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(text.as_bytes())?;
                drop(stdin);
                child.wait()?;
                return Ok(());
            }
        }

        Err(anyhow::anyhow!("xclip/xsel not available"))
    }

    /// Attempts to set text to clipboard with OSC52 escape sequence
    /// Works in many modern terminals, including over SSH.
    fn set_text_osc52(text: &str) -> anyhow::Result<()> {
        let encoded = STANDARD.encode(text);
        let seq = format!("\x1b]52;c;{encoded}\x07");
        if let Err(e) = std::io::Write::write_all(&mut std::io::stdout(), seq.as_bytes()) {
            return Err(anyhow::anyhow!("Failed to send OSC52 sequence").context(e));
        }
        if let Err(e) = std::io::Write::flush(&mut std::io::stdout()) {
            return Err(anyhow::anyhow!("Failed to flush OSC52 sequence").context(e));
        }
        Ok(())
    }
}

#[cfg(any(target_os = "android", target_os = "emscripten"))]
mod internal {
    pub fn set_text(_text: &str) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("No clipboard available"))
    }
}

pub fn set_text(text: &str) -> anyhow::Result<()> {
    internal::set_text(text).context("Failed to copy")
}
