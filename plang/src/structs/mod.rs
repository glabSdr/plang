//! Everything related to `struct` and `impl`.

/// Struct definitions: parsing and conversion to fasm `struc` blocks.
pub mod definitions;
/// Replacement of field names with memory operands.
pub mod fields;
/// Parsing of `impl` blocks and conversion of methods to functions.
pub mod impls;
/// Method call syntax: `object.method(args)`.
pub mod method_calls;
/// Early collection of struct definitions, including `use`-d files.
pub mod prescan;
