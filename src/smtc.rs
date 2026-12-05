//! Windows media controls (SMTC): "now playing" in the volume flyout and on the
//! lock screen, and the hardware media keys routed to PlayForge.

use crate::app::WM_SMTC;
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Media::{MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls, SystemMediaTransportControlsButtonPressedEventArgs};
use windows::Win32::Foundation::*;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub struct Smtc {
    c: SystemMediaTransportControls,
    token: EventRegistrationToken,
}

impl Smtc {
    pub fn new(hwnd: HWND) -> Option<Smtc> {
        let interop = windows::core::factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>().ok()?;
        let c: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd) }.ok()?;
        let _ = c.SetIsPlayEnabled(true);
        let _ = c.SetIsPauseEnabled(true);
        let _ = c.SetIsStopEnabled(true);
        let _ = c.SetIsNextEnabled(true);
        let _ = c.SetIsPreviousEnabled(true);
        let _ = c.SetIsEnabled(false);
        let h = hwnd.0 as isize;
        let handler = TypedEventHandler::<SystemMediaTransportControls, SystemMediaTransportControlsButtonPressedEventArgs>::new(move |_, args| {
            if let Some(a) = args.as_ref() {
                let b = a.Button()?;
                unsafe {
                    let _ = PostMessageW(HWND(h as *mut _), WM_SMTC, WPARAM(b.0 as usize), LPARAM(0));
                }
            }
            Ok(())
        });
        let token = c.ButtonPressed(&handler).ok()?;
        Some(Smtc { c, token })
    }

    pub fn update(&self, loaded: bool, paused: bool, title: &str, video: bool) {
        let c = &self.c;
        if !loaded {
            let _ = c.SetPlaybackStatus(MediaPlaybackStatus::Closed);
            let _ = c.SetIsEnabled(false);
            return;
        }
        let _ = c.SetIsEnabled(true);
        let _ = c.SetPlaybackStatus(if paused { MediaPlaybackStatus::Paused } else { MediaPlaybackStatus::Playing });
        if let Ok(du) = c.DisplayUpdater() {
            let _ = du.SetType(if video { MediaPlaybackType::Video } else { MediaPlaybackType::Music });
            let t = windows::core::HSTRING::from(title);
            if video {
                if let Ok(vp) = du.VideoProperties() {
                    let _ = vp.SetTitle(&t);
                    let _ = vp.SetSubtitle(&windows::core::HSTRING::from("PlayForge"));
                }
            } else if let Ok(mp) = du.MusicProperties() {
                let _ = mp.SetTitle(&t);
                let _ = mp.SetArtist(&windows::core::HSTRING::from("PlayForge"));
            }
            let _ = du.Update();
        }
    }
}

impl Drop for Smtc {
    fn drop(&mut self) {
        let _ = self.c.RemoveButtonPressed(self.token);
        let _ = self.c.SetIsEnabled(false);
    }
}
