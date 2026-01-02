enum VaultSource {
    LocalFile,
    Cloud,
    SyncServer,
}

pub struct VaultMetadata {
    name: String,
    source: VaultSource,
}
