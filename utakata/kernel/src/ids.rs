//! Typed ids. Every id is a dense index into a `Vec` in [`crate::world::World`],
//! handed out monotonically and never reused (the dead stay in the tables: they
//! are history). Each type has a `NONE` sentinel so that plain structs can hold
//! "nobody" without an `Option` per field. In JSON, `NONE` is written as `-1`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! id_type {
    ($(#[$m:meta])* $name:ident($inner:ty)) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct $name(pub $inner);

        impl $name {
            pub const NONE: $name = $name(<$inner>::MAX);
            #[inline]
            pub fn ix(self) -> usize {
                self.0 as usize
            }
            #[inline]
            pub fn from_ix(i: usize) -> $name {
                debug_assert!(i < <$inner>::MAX as usize);
                $name(i as $inner)
            }
            #[inline]
            pub fn is_none(self) -> bool {
                self.0 == <$inner>::MAX
            }
            #[inline]
            pub fn is_some(self) -> bool {
                self.0 != <$inner>::MAX
            }
            /// `Some(self)` unless this is the `NONE` sentinel.
            #[inline]
            pub fn opt(self) -> Option<$name> {
                if self.is_none() {
                    None
                } else {
                    Some(self)
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::NONE
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_i64(if self.is_none() { -1 } else { self.0 as i64 })
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let v = i64::deserialize(d)?;
                if v < 0 {
                    Ok(Self::NONE)
                } else if v >= <$inner>::MAX as i64 {
                    Err(serde::de::Error::custom("id out of range"))
                } else {
                    Ok($name(v as $inner))
                }
            }
        }
    };
}

id_type!(
    /// A person, living or dead.
    PersonId(u32)
);
id_type!(
    /// A household (people sharing one roof and one purse).
    HouseId(u32)
);
id_type!(
    /// A settlement. `NONE` as an event place means "the whole region".
    SettleId(u16)
);
id_type!(
    /// A realm (inert until M3).
    RealmId(u8)
);
id_type!(
    /// An entry of the event log.
    EventId(u32)
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_round_trips_as_minus_one() {
        assert_eq!(serde_json::to_string(&PersonId::NONE).unwrap(), "-1");
        assert_eq!(serde_json::to_string(&PersonId(7)).unwrap(), "7");
        assert_eq!(serde_json::from_str::<PersonId>("-1").unwrap(), PersonId::NONE);
        assert_eq!(serde_json::from_str::<SettleId>("3").unwrap(), SettleId(3));
        assert!(serde_json::from_str::<RealmId>("255").is_err());
        assert!(PersonId::NONE.is_none() && PersonId(0).is_some());
        assert_eq!(PersonId::NONE.opt(), None);
        assert_eq!(HouseId::from_ix(5).ix(), 5);
    }
}
