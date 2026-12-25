#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub enabled: bool,
}

pub struct PluginRegistry {
    plugins: Vec<PluginInfo>,
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self {
            plugins: vec![
                PluginInfo {
                    id: "core.git_status",
                    name: "Git status",
                    summary: "Tracks branch and modified badges in the file tree.",
                    enabled: true,
                },
                PluginInfo {
                    id: "core.outline",
                    name: "Code outline",
                    summary: "Extracts functions, types, and classes for quick navigation.",
                    enabled: true,
                },
                PluginInfo {
                    id: "core.rshell_accent",
                    name: "rshell accent sync",
                    summary: "Follows live accent colours from rshell when available.",
                    enabled: true,
                },
            ],
        }
    }
}

impl PluginRegistry {
    pub fn all(&self) -> &[PluginInfo] {
        &self.plugins
    }

    pub fn active_count(&self) -> usize {
        self.plugins.iter().filter(|p| p.enabled).count()
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        if let Some(plugin) = self.plugins.iter_mut().find(|p| p.id == id) {
            plugin.enabled = enabled;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugins_registry_tracks_active_count() {
        let mut reg = PluginRegistry::default();
        assert_eq!(reg.active_count(), 3);
        reg.set_enabled("core.outline", false);
        assert_eq!(reg.active_count(), 2);
    }
}
