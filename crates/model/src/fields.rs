//! The closed lists of what can be set.

/// Declares what can be set on a thing, once. It makes the struct that holds the values (each `None` until it's set),
/// an enum of the fields, and an enum of a field with its value.
///
/// Whatever turns a setup into something else (packets, files) matches on the value enum without a wildcard. So a
/// field is added with one line here, and the code doesn't compile until every one of those places handles it.
macro_rules! fields {
    (
        $(#[$struct_doc:meta])* struct $Struct:ident;
        $(#[$field_doc:meta])* enum $Field:ident;
        $(#[$value_doc:meta])* enum $Value:ident;
        $( $(#[$doc:meta])* $field:ident: $Type:ty = $Variant:ident, $name:literal; )*
    ) => {
        $(#[$struct_doc])*
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct $Struct {
            $( $(#[$doc])* pub $field: Option<$Type>, )*
        }

        $(#[$field_doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $Field {
            $( $(#[$doc])* $Variant, )*
        }

        $(#[$value_doc])*
        #[derive(Clone, Debug, PartialEq)]
        pub enum $Value {
            $( $(#[$doc])* $Variant($Type), )*
        }

        impl $Field {
            pub const ALL: &'static [$Field] = &[$( $Field::$Variant, )*];

            pub fn name(self) -> &'static str {
                match self { $( $Field::$Variant => $name, )* }
            }

            pub fn from_name(name: &str) -> Option<$Field> {
                Self::ALL.iter().copied().find(|field| field.name() == name)
            }
        }

        impl $Value {
            pub fn field(&self) -> $Field {
                match self { $( $Value::$Variant(_) => $Field::$Variant, )* }
            }
        }

        impl $Struct {
            pub fn get(&self, field: $Field) -> Option<$Value> {
                match field { $( $Field::$Variant => self.$field.clone().map($Value::$Variant), )* }
            }

            pub fn set(&mut self, value: $Value) {
                match value { $( $Value::$Variant(v) => self.$field = Some(v), )* }
            }

            pub fn clear(&mut self, field: $Field) {
                match field { $( $Field::$Variant => self.$field = None, )* }
            }

            pub fn is_empty(&self) -> bool {
                true $( && self.$field.is_none() )*
            }

            /// What's set, in the list's order.
            pub fn values(&self) -> impl Iterator<Item = $Value> + '_ {
                $Field::ALL.iter().filter_map(|f| self.get(*f))
            }
        }
    };
}
