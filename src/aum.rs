/// Ask-User-for-perMission gate. Destructive actions require an explicit
/// `confirm` flag; the model may never self-approve.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Risk {
    ReadOnly,
    Create,      // new file/folder only
    Destructive, // update/move/delete/upload
}

pub struct Decision {
    pub allowed: bool,
    pub message: String,
}

pub fn gate(risk: Risk, confirm: bool, describe: &str) -> Decision {
    match risk {
        Risk::ReadOnly | Risk::Create => Decision {
            allowed: true,
            message: String::new(),
        },
        Risk::Destructive if confirm => Decision {
            allowed: true,
            message: String::new(),
        },
        Risk::Destructive => Decision {
            allowed: false,
            message: format!(
                "Nothing changed. Ask the user for explicit permission to {describe}, then retry with confirm=true."
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destructive_needs_confirm() {
        let d = gate(Risk::Destructive, false, "delete x");
        assert!(!d.allowed);
        assert!(d.message.contains("explicit permission"));
        assert!(gate(Risk::Destructive, true, "delete x").allowed);
        assert!(gate(Risk::ReadOnly, false, "read").allowed);
    }
}
