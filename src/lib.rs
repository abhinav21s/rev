pub mod error;
pub mod index;
pub mod objects;
pub mod utils;
pub type Result<T> = std::result::Result<T, error::Error>;
pub mod repository;
