//! The other end's sound overheard on its way to the speaker, as it came:
//! before the user's own loudness for them, so muting them here does not
//! stop live captions.

use std::sync::{Mutex, PoisonError};

/// Where the other end's frames are copied to while someone listens.
#[derive(Debug, Default)]
pub(super) struct Tap(Mutex<Option<async_channel::Sender<Vec<i16>>>>);

impl Tap {
    /// Starts copying the frames, up to `backlog` of them waiting; a
    /// listener already there stops hearing them.
    pub(super) fn open(&self, backlog: usize) -> async_channel::Receiver<Vec<i16>> {
        let (sender, receiver) = async_channel::bounded(backlog.max(1));
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
        receiver
    }

    /// Stops copying the frames: the listener's end closes.
    pub(super) fn close(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Copies `frame` to the listener, if any, in the speaker's callback:
    /// it never waits, neither for the lock nor for a listener behind,
    /// whose frames are lost instead.
    pub(super) fn hear(&self, frame: &[i16]) {
        if let Ok(listener) = self.0.try_lock()
            && let Some(listener) = listener.as_ref()
        {
            let _ = listener.try_send(frame.to_vec());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Tap;

    #[test]
    fn copies_frames_only_while_open_and_drops_them_when_behind() {
        let tap = Tap::default();
        tap.hear(&[1; 4]);
        let frames = tap.open(2);
        for sample in 1..=3 {
            tap.hear(&[sample; 4]);
        }
        assert_eq!(frames.try_recv().ok(), Some(vec![1; 4]));
        assert_eq!(frames.try_recv().ok(), Some(vec![2; 4]));
        assert!(
            frames.try_recv().is_err(),
            "the third frame came while full"
        );
        tap.close();
        tap.hear(&[4; 4]);
        assert!(frames.is_closed());
    }
}
