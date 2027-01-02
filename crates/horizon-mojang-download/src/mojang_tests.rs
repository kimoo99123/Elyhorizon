#[cfg(test)]
mod tests {
    use crate::mojang::{java_platform, relative};
    use crate::sources::Pins;

    #[test]
    fn test_pins_for_version() {
        let pins = Pins::for_version("26.3", "abcd1234abcd1234abcd1234abcd1234abcd1234");
        assert_eq!(pins.version, "26.3");
        assert_eq!(pins.client_sha1, "");
        assert_eq!(pins.manifests, vec!["abcd1234abcd1234abcd1234abcd1234abcd1234".to_string()]);
    }

    #[test]
    fn test_relative_safe() {
        assert_eq!(relative("libraries/com/mojang/minecraft/26.3/minecraft-26.3-client.jar").unwrap(),
                   std::path::PathBuf::from("libraries/com/mojang/minecraft/26.3/minecraft-26.3-client.jar"));
    }

    #[test]
    fn test_relative_rejects_traversal() {
        assert!(relative("../../../etc/passwd").is_err());
    }

    #[test]
    fn test_relative_rejects_backslash() {
        assert!(relative("libraries\\foo.jar").is_err());
    }

    #[test]
    fn test_java_platform_known_targets() {
        // The function returns a Mojang platform name for the host; we only check the shapes we
        // compiled for are reachable via the host, because the exact name depends on the host.
        let p = java_platform();
        assert!(p.is_some());
    }
}
