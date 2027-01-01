pub const VERSION: &str = "1.0.0";
pub const REPO: &str = "copypastedusername/NierTrainer";
pub const ASSET: &str = "NierTrainer.exe";

pub const BUILD_COMMIT: &str = match option_env!("NIER_BUILD_COMMIT") {
    Some(c) => c,
    None => "",
};
