pub mod error;
pub mod objects;
pub type Result<T> = std::result::Result<T, error::Error>;
pub mod repository;
