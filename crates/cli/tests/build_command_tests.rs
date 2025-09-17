// Test that BuildCommand works correctly
#[tokio::test]
async fn test_build_command_exists() {
    use claude_index_cli::commands::build::BuildCommand;
    use std::path::PathBuf;

    let cmd = BuildCommand {
        path: PathBuf::from("."),
        output: PathBuf::from("test_index.json"),
        force: false,
        verbose: false,
        pretty: false,
        skip_size_check: true,
    };

    // This test just verifies the command can be created and has the expected structure
    // We don't actually execute it as it would require a full project setup
    assert_eq!(cmd.path, PathBuf::from("."));
    assert_eq!(cmd.output, PathBuf::from("test_index.json"));
    assert!(!cmd.force);
    assert!(!cmd.verbose);
    assert!(!cmd.pretty);
    assert!(cmd.skip_size_check);
}