//! How hard a new password is to guess, and the least that may be chosen (ADR-0024).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordStrength {
    /// From 0, guessed almost at once, to 4.
    pub score: u8,
    /// What makes it easy to guess, where the estimator can name it.
    pub warning: Option<String>,
}

/// Words an attacker aiming at this app would try early.
const APP_WORDS: [&str; 4] = ["mfa", "provider", "mfaprovider", "authenticator"];

/// "Fair".
pub const MIN_NEW_PASSWORD_SCORE: u8 = 2;

impl PasswordStrength {
    /// Whether a new password this strong may be chosen. Passwords already in use are never
    /// held to this.
    #[must_use]
    pub fn is_acceptable(&self) -> bool {
        self.score >= MIN_NEW_PASSWORD_SCORE
    }
}

#[must_use]
pub fn password_strength(password: &str) -> PasswordStrength {
    if password.is_empty() {
        return PasswordStrength {
            score: 0,
            warning: None,
        };
    }
    let estimate = zxcvbn::zxcvbn(password, &APP_WORDS);
    PasswordStrength {
        score: u8::from(estimate.score()),
        warning: estimate
            .feedback()
            .and_then(zxcvbn::feedback::Feedback::warning)
            .map(|warning| warning.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_typed_scores_nothing_and_warns_of_nothing() {
        let strength = password_strength("");
        assert_eq!((strength.score, strength.warning), (0, None));
    }

    #[test]
    fn a_common_password_scores_lowest_and_says_why() {
        let strength = password_strength("password");
        assert_eq!(strength.score, 0);
        assert!(strength.warning.is_some());
    }

    #[test]
    fn digits_and_symbols_do_not_rescue_a_common_word() {
        assert!(password_strength("Password1!").score <= 1);
    }

    #[test]
    fn the_apps_own_name_is_easy_to_guess() {
        assert!(password_strength("mfaprovider").score <= 1);
        assert!(password_strength("Authenticator").score <= 1);
    }

    #[test]
    fn several_unrelated_words_score_highest() {
        let strength = password_strength("violet-harbor-cactus-ledger-ninety");
        assert_eq!((strength.score, strength.warning), (4, None));
    }

    #[test]
    fn fair_is_the_least_that_may_be_chosen() {
        for score in 0..=4 {
            let strength = PasswordStrength {
                score,
                warning: None,
            };
            assert_eq!(strength.is_acceptable(), score >= 2, "score {score}");
        }
    }

    #[test]
    fn a_very_long_password_is_rated_without_trouble() {
        assert!(password_strength(&"a".repeat(10_000)).score <= 1);
    }
}
