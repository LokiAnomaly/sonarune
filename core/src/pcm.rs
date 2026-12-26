//! Where the visualizer's audio frames go.

/// One consumer of the audio tap.
pub trait PcmSink: Send {
    /// Unique among the live sinks; unsubscribing names it.
    fn id(&self) -> u32;
    /// False once the consumer is gone.
    fn send(&self, frame: Vec<u8>) -> bool;
}
