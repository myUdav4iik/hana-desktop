#[macro_export]
macro_rules! get_config_env {
    ($key:literal) => {
        std::env::var($key)
            .ok()
            .or_else(|| option_env!($key).map(|s| s.to_string()))
    };
}