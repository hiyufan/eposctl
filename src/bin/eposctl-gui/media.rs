//! Pausing music and videos through Windows' media controls, the ones on the
//! lock screen and the volume flyout.

use eposctl::audio::{self, Flow};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};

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
