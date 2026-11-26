#[macro_export]
macro_rules! split_once {
    ($word:ident, $rmd:ident = $str:expr) => {
        let ($word, $rmd) = $str.split_once(' ').unwrap_or(($str, ""));
        let $rmd = $rmd.trim();
    };
}

#[macro_export]
macro_rules! is_valid_identifier {
    ($val:expr) => {
        $val.len() > 0
            && $val.len() <= 32
            && $val
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
}

#[macro_export]
macro_rules! is_valid_player_username {
    ($val:expr) => {
        $val.len() > 0
            && $val.len() <= 32
            && $val
                .chars()
                .all(|c| c == '_' || (!c.is_whitespace() && !c.is_ascii_punctuation()))
    };
}

#[macro_export]
macro_rules! is_valid_prefixed_id {
    ($val:expr, $prefix:expr) => {
        $val.starts_with($prefix) && is_valid_identifier!($val.strip_prefix($prefix).unwrap_or(""))
    };
}

#[macro_export]
macro_rules! error_prefixed_id {
    ($x:literal, $prefix:literal) => {
        concat!(
            $x,
            " must begin with '",
            $prefix,
            "' and contain only lowercase letters, digits, underscores, and maximum 32 characters"
        )
    };
}

#[macro_export]
macro_rules! f {
    () => {
        String::new()
    };
    (@accum $mode:ident [] [] []) => {
        String::new()
    };
    (@accum SPACED [($lit_head:expr) $(($lit:expr))*] [$(($exp:expr))*] []) => {
        format!(concat!($lit_head $(, " ", $lit)*), $(($exp)),*)
    };
    (@accum NO_SPACED [($lit_head:expr) $(($lit:expr))*] [$(($exp:expr))*] []) => {
        format!(concat!($lit_head $(, $lit)*), $(($exp)),*)
    };
    (@accum SPACED [$(($lit:expr))*] [$(($exp:expr))*] [($($next:tt)*) $($rest:tt)*]) => {
        $crate::f!(@accum SPACED [$(($lit))* ("{}")] [$(($exp))* ($crate::f!(@accum NO_SPACED [] [] [$($next)*]))] [$($rest)*])
    };
    (@accum NO_SPACED [$(($lit:expr))*] [$(($exp:expr))*] [($($next:tt)*) $($rest:tt)*]) => {
        $crate::f!(@accum NO_SPACED [$(($lit))* ("{}")] [$(($exp))* ($crate::f!(@accum SPACED [] [] [$($next)*]))] [$($rest)*])
    };
    (@accum $mode:ident [$(($lit:expr))*] [$(($exp:expr))*] [[$next:literal] $($rest:tt)*]) => {
        $crate::f!(@accum $mode [$(($lit))* (stringify!($next))] [$(($exp))*] [$($rest)*])
    };
    (@accum $mode:ident [$(($lit:expr))*] [$(($exp:expr))*] [$next:literal $($rest:tt)*]) => {
        $crate::f!(@accum $mode [$(($lit))* ("{}")] [$(($exp))* ($next)] [$($rest)*])
    };
    (@accum $mode:ident [$(($lit:expr))*] [$(($exp:expr))*] [{$next:expr} $($rest:tt)*]) => {
        $crate::f!(@accum $mode [$(($lit))* ("{}")] [$(($exp))* ($next)] [$($rest)*])
    };
    (@accum $mode:ident [$(($lit:expr))*] [$(($exp:expr))*] [$next:tt $($rest:tt)*]) => {
        $crate::f!(@accum $mode [$(($lit))* (stringify!($next))] [$(($exp))*] [$($rest)*])
    };
    ($($tokens:tt)+) => {
        $crate::f!(@accum SPACED [] [] [$($tokens)+])
    };
}

use ahash::{HashMap, HashMapExt};
use std::fmt;

pub struct Storage {
    data: HashMap<&'static str, i64>,
}

impl Storage {
    pub fn new() -> Self {
        Self {
            data: HashMap::new(),
        }
    }
    pub fn remove(&mut self, id: &str, amount: i64) -> Option<&'static str> {
        let (key, mut val) = self.data.remove_entry(id)?;
        val -= amount;
        if val > 0 {
            self.data.insert(key, val);
        }
        Some(key)
    }
    pub fn add(&mut self, id: &'static str, amount: i64) {
        let val = *self.data.get(id).unwrap_or(&0);
        self.data.insert(id, val + amount);
    }
    pub fn have(&mut self, id: &str, amount: i64) -> bool {
        *self.data.get(id).unwrap_or(&0) >= amount
    }
}

impl Default for Storage {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> IntoIterator for &'a Storage {
    type Item = (&'a &'static str, &'a i64);
    type IntoIter = std::collections::hash_map::Iter<'a, &'static str, i64>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter()
    }
}

impl fmt::Display for Storage {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut txt = String::new();
        txt.push('[');
        for (id, amount) in &self.data {
            for _ in 0..*amount {
                txt.push('"');
                txt.push_str(id);
                txt.push_str("\",");
            }
        }
        if txt.len() > 1 {
            txt.pop();
        }
        txt.push(']');
        f.write_str(&txt)
    }
}
