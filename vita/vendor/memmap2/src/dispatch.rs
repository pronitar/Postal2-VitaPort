#[cfg(not(target_os = "vita"))]
#[path = "lib.rs"]
mod native;
#[cfg(not(target_os = "vita"))]
pub use native::*;

#[cfg(any(test, target_os = "vita"))]
mod vita;
#[cfg(target_os = "vita")]
pub use vita::Mmap;
