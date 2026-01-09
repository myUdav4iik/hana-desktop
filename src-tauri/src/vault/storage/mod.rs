pub mod local;
pub mod traits;
pub mod cloud;

pub use traits::VaultStorage;
pub use local::FileStorage;
pub use cloud::CloudStorage;