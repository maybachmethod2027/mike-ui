use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Identity {
    pub name: &'static str,
    pub version: &'static str,
    pub authors: &'static str,
    pub folder: &'static str,
}

#[macro_export]
macro_rules! identity {
    ($name:expr) => {
        $crate::identity::Identity { name: $name, version: env!("CARGO_PKG_VERSION"), authors: env!("CARGO_PKG_AUTHORS"), folder: $name }
    };
    ($name:expr, $folder:expr) => {
        $crate::identity::Identity { name: $name, version: env!("CARGO_PKG_VERSION"), authors: env!("CARGO_PKG_AUTHORS"), folder: $folder }
    };
}

impl Identity {
    pub fn byline(&self) -> String {
        let names: Vec<&str> = self.authors.split(':').map(|author| author.split('<').next().unwrap_or(author).trim()).filter(|author| !author.is_empty()).collect();
        match names.as_slice() {
            [] => String::new(),
            [one] => format!("By {one}"),
            [first @ .., last] => format!("By {} and {last}", first.join(", ")),
        }
    }

    pub fn data_folder(&self) -> PathBuf {
        let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        base.join(self.folder)
    }

    pub fn cache_folder(&self) -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_CACHE_HOME")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        base.join(self.folder)
    }

    pub fn preview_folder(&self) -> PathBuf {
        std::env::temp_dir().join(format!("{}-preview", self.folder))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byline_joins_authors() {
        let mut identity = Identity { name: "App", version: "1.0.0", authors: "", folder: "App" };
        assert_eq!(identity.byline(), "");
        identity.authors = "sam <sam@example.com>";
        assert_eq!(identity.byline(), "By sam");
        identity.authors = "a:b:c";
        assert_eq!(identity.byline(), "By a, b and c");
    }
}
