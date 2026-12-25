//! The format Windows mixes a playback device in: how many channels games get.
//!
//! The EPOS driver's surround turns a 7.1 signal into headphone sound. When
//! Windows uses a stereo format for the device, games only send two channels
//! and there is no direction left to work with.

use windows::Win32::Media::Audio::{
    AUDCLNT_E_UNSUPPORTED_FORMAT, AUDCLNT_SHAREMODE_EXCLUSIVE, IAudioClient, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    WAVEFORMATEXTENSIBLE_0,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree};
use windows::core::{GUID, HSTRING, Result};

use super::{Endpoint, Flow, default_id, endpoints, enumerator, is_epos};

const WAVE_FORMAT_EXTENSIBLE: u16 = 0xfffe;
const PCM_SUBTYPE: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
/// 7.1 with side speakers, the only multichannel layout the EPOS driver takes.
const SPEAKERS_7_1: u32 = 0x63f;
const CHANNELS_7_1: u16 = 8;
const RATE_7_1: u32 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MixFormat {
    pub channels: u16,
    pub rate: u32,
}

impl MixFormat {
    pub fn is_7_1(self) -> bool {
        self.channels == CHANNELS_7_1
    }
}

/// A playback device's current format, and whether it could be 7.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playback {
    pub mix: MixFormat,
    /// The device takes 7.1; `None` if it would not say.
    pub offers_7_1: Option<bool>,
}

impl Playback {
    /// Windows uses another format although the device may take 7.1.
    pub fn misses_7_1(self) -> bool {
        !self.mix.is_7_1() && self.offers_7_1 != Some(false)
    }
}

/// Read the format of the playback device `id`. Changes nothing and plays nothing.
pub fn playback(id: &str) -> Result<Playback> {
    let en = enumerator()?;
    // SAFETY: `id` is an endpoint ID and COM is initialized by `enumerator`.
    // The mix format is a valid WAVEFORMATEX that this function has to free.
    unsafe {
        let client: IAudioClient = en.GetDevice(&HSTRING::from(id))?.Activate(CLSCTX_ALL, None)?;
        let raw = client.GetMixFormat()?;
        let format = *raw;
        CoTaskMemFree(Some(raw.cast()));
        let mix = MixFormat { channels: format.nChannels, rate: format.nSamplesPerSec };
        Ok(Playback { mix, offers_7_1: offers_7_1(&client) })
    }
}

/// Ask the driver itself (exclusive mode, but no stream is opened) for 7.1 at
/// 48 kHz in the sample sizes in use: 16 bits, 24 bits, 24 bits in 32.
fn offers_7_1(client: &IAudioClient) -> Option<bool> {
    let mut answers = [(16, 16), (24, 24), (32, 24)].map(|(container, valid)| {
        let format = pcm_7_1(container, valid);
        // SAFETY: the format is a complete WAVEFORMATEXTENSIBLE; exclusive mode returns no closest match.
        let answer = unsafe { client.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, &raw const format.Format, None) };
        if answer.is_ok() { Some(true) } else { (answer == AUDCLNT_E_UNSUPPORTED_FORMAT).then_some(false) }
    });
    // A yes beats "would not say", which beats a no.
    answers.sort_by_key(|a| match a {
        Some(true) => 0,
        None => 1,
        Some(false) => 2,
    });
    answers[0]
}

fn pcm_7_1(container_bits: u16, valid_bits: u16) -> WAVEFORMATEXTENSIBLE {
    let block = CHANNELS_7_1 * container_bits / 8;
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE,
            nChannels: CHANNELS_7_1,
            nSamplesPerSec: RATE_7_1,
            nAvgBytesPerSec: RATE_7_1 * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: container_bits,
            cbSize: 22,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: valid_bits },
        dwChannelMask: SPEAKERS_7_1,
        SubFormat: PCM_SUBTYPE,
    }
}

/// The EPOS playback device that should be switched to 7.1, if any.
pub fn epos_missing_7_1() -> Result<Option<(Endpoint, MixFormat)>> {
    let default = default_id(Flow::Output)?;
    let found: Vec<_> = endpoints(Flow::Output)?
        .into_iter()
        .filter(|e| is_epos(&e.name))
        .filter_map(|e| playback(&e.id).ok().map(|p| (e, p)))
        .collect();
    let formats: Vec<_> = found.iter().map(|(e, p)| (Some(&e.id) == default.as_ref(), *p)).collect();
    Ok(pick(&formats).map(|i| (found[i].0.clone(), found[i].1.mix)))
}

/// Which of the EPOS devices, given as (is the default, format), needs 7.1. The
/// default is what games play on. Otherwise one device in 7.1 is enough: the
/// other may be meant for chat.
fn pick(devices: &[(bool, Playback)]) -> Option<usize> {
    if let Some(i) = devices.iter().position(|&(default, _)| default) {
        return devices[i].1.misses_7_1().then_some(i);
    }
    if devices.iter().any(|(_, p)| p.mix.is_7_1()) {
        return None;
    }
    devices.iter().position(|(_, p)| p.misses_7_1())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(channels: u16, offers_7_1: Option<bool>) -> Playback {
        Playback { mix: MixFormat { channels, rate: 48_000 }, offers_7_1 }
    }

    #[test]
    fn only_a_device_that_may_take_7_1_misses_it() {
        assert!(!device(8, Some(true)).misses_7_1());
        assert!(!device(8, None).misses_7_1());
        assert!(device(2, Some(true)).misses_7_1());
        assert!(device(2, None).misses_7_1());
        assert!(!device(2, Some(false)).misses_7_1());
    }

    #[test]
    fn the_default_device_decides() {
        let (stereo, surround) = (device(2, Some(true)), device(8, Some(true)));
        assert_eq!(pick(&[(false, surround), (true, stereo)]), Some(1));
        assert_eq!(pick(&[(false, stereo), (true, surround)]), None);
    }

    #[test]
    fn without_a_default_one_7_1_device_is_enough() {
        let (stereo, surround) = (device(2, Some(true)), device(8, Some(true)));
        assert_eq!(pick(&[(false, stereo), (false, surround)]), None);
        assert_eq!(pick(&[(false, device(1, Some(false))), (false, stereo)]), Some(1));
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn the_7_1_format_is_consistent() {
        let f = pcm_7_1(32, 24).Format;
        let (block, bytes) = (f.nBlockAlign, f.nAvgBytesPerSec);
        assert_eq!((block, bytes), (32, 1_536_000));
    }
}
