#[cfg(test)]
mod tests {
    use crate::downloads::{Config, Artifact};
    use std::path::Path;

    #[test]
    fn test_config_default() {
        let c = Config::default();
        assert_eq!(c.files, 16);
        assert_eq!(c.connections, 32);
        assert_eq!(c.per_host, 16);
        assert_eq!(c.segments, 8);
        assert_eq!(c.threshold, 32 << 20);
        assert_eq!(c.minimum_segment, 4 << 20);
        assert_eq!(c.connect_timeout.as_secs(), 10);
        assert_eq!(c.read_timeout.as_secs(), 30);
        assert_eq!(c.retries, 5);
        assert_eq!(c.buffer, 128 << 10);
    }

    #[test]
    fn test_config_clamped() {
        let c = Config {
            files: 0,
            connections: 2000,
            per_host: 2000,
            segments: 20,
            threshold: 0,
            minimum_segment: 0,
            connect_timeout: std::time::Duration::from_secs(0),
            read_timeout: std::time::Duration::from_secs(0),
            retries: 0,
            buffer: 1024,
        };
        let d = crate::downloads::Downloader::new(c);
        assert!(d.is_ok());
        let d = d.unwrap();
        assert!(d.config.files >= 1);
        assert!(d.config.files <= 1024);
        assert!(d.config.connections >= 1);
        assert!(d.config.connections <= 1024);
        assert!(d.config.per_host >= 1);
        assert!(d.config.per_host <= 1024);
        assert!(d.config.segments >= 1);
        assert!(d.config.segments <= 16);
        assert!(d.config.connect_timeout.as_secs() >= 1);
        assert!(d.config.read_timeout.as_secs() >= 1);
        assert!(d.config.buffer >= 64 << 10);
        assert!(d.config.buffer <= 256 << 10);
    }

    #[test]
    fn test_artifact_fields() {
        let a = Artifact {
            url: "https://example.com/file".into(),
            path: Path::new("/tmp/file").into(),
            sha1: "abc".into(),
            size: Some(100),
        };
        assert_eq!(a.url, "https://example.com/file");
        assert_eq!(a.path, Path::new("/tmp/file"));
        assert_eq!(a.sha1, "abc");
        assert_eq!(a.size, Some(100));
    }
}
