//! Generates the YouTube live chat gRPC client from `proto/stream_list.proto`.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // WHY: the vendored protoc, so building needs no protobuf compiler installed. prost-build reads
    // PROTOC; setting it here affects only this build script's own process.
    // SAFETY: a build script is single-threaded here; nothing else reads the environment at once.
    unsafe { std::env::set_var("PROTOC", protoc_bin_vendored::protoc_bin_path()?) };
    tonic_prost_build::configure()
        .build_server(false)
        .build_transport(false)
        .compile_protos(&["proto/stream_list.proto"], &["proto"])?;
    println!("cargo:rerun-if-changed=proto/stream_list.proto");
    Ok(())
}
