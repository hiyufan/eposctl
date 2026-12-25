//! Music and videos in other programs: pausing them through Windows' media
//! controls (the ones on the volume flyout), and the play / pause key.

use eposctl::audio::{self, Flow};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VK_MEDIA_PLAY_PAUSE,
};

/// Press the play / pause key of a media keyboard. Windows passes it to the
/// program that played last.
pub fn play_pause() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VK_MEDIA_PLAY_PAUSE, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    };
    let press = [key(KEYEVENTF_EXTENDEDKEY), key(KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)];
    // SAFETY: a valid array of its own length and the size of its elements.
    unsafe { SendInput(press.len() as u32, press.as_ptr(), size_of::<INPUT>() as i32) };
}

/// Whether Windows plays sound on the EPOS headset right now. Blocks.
pub fn plays_on_headset() -> bool {
    let Ok(Some(current)) = audio::default_id(Flow::Output) else { return false };
    let all = audio::endpoints(Flow::Output).unwrap_or_default();
    all.iter().any(|e| e.id == current && audio::is_epos(&e.name))
}

/// Pause every program that is playing. Programs without media controls (games,
/// voice chat) are not affected. Blocks; call it off the UI thread.
pub fn pause_all() -> windows::core::Result<()> {
    for session in Manager::RequestAsync()?.get()?.GetSessions()? {
        // One program failing should not keep the others playing.
        let status = session.GetPlaybackInfo().and_then(|info| info.PlaybackStatus());
        if status == Ok(Status::Playing) {
            let _ = session.TryPauseAsync().and_then(|done| done.get());
        }
    }
    Ok(())
}
