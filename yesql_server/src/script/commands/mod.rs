use crate::script::executor::ProgramContext;
use lazy_static::lazy_static;
use std::collections::BTreeMap;

mod control;
mod data;
mod database;
mod insert;
mod select;
mod table;
mod index;
mod yank;

lazy_static! {
    /// Internal commands supported by shell
    pub static ref INTERNAL_COMMANDS: BTreeMap<String, ProgramContext> = {
        let mut table = BTreeMap::default();
        table.insert(String::from("let"), ProgramContext::from_function(None, "let", data::declare));
        table.insert(String::from("get"), ProgramContext::from_function(None, "get", data::get));
        table.insert(String::from("key"), ProgramContext::from_function(None, "key", data::key));
        table.insert(String::from("unique"), ProgramContext::from_function(None, "unique", data::unique));
        table.insert(String::from("default"), ProgramContext::from_function(None, "default", data::default));
        table.insert(String::from("reference"), ProgramContext::from_function(None, "reference", data::reference));
        table.insert(String::from("autoincrement"), ProgramContext::from_function(None, "autoincrement", data::autoincrement));
        table.insert(String::from("get_databases"), ProgramContext::from_function(None, "get_databases", database::get_databases));
        table.insert(String::from("get_tables"), ProgramContext::from_function(None, "get_tables", table::get_tables));
        table.insert(String::from("inspect_table"), ProgramContext::from_function(None, "inspect_table", table::inspect_table));
        table.insert(String::from("dump"),ProgramContext::from_function(None, "dump", database::dump));
        table.insert(String::from("message"),ProgramContext::from_function(None, "message", control::message));
        table.insert(String::from("create_database"),ProgramContext::from_function(None, "create_database", database::create_database));
        table.insert(String::from("use_database"),ProgramContext::from_function(None, "use_database", database::use_database));
        table.insert(String::from("delete_database"),ProgramContext::from_function(None, "delete_database", database::delete_database));
        table.insert(String::from("create_table"),ProgramContext::from_function(None, "create_table", table::create_table));
        table.insert(String::from("create_index"),ProgramContext::from_function(None, "create_index", index::create_index));
        table.insert(String::from("delete_table"),ProgramContext::from_function(None, "delete_table", table::delete_table));
        table.insert(String::from("delete_index"),ProgramContext::from_function(None, "delete_index", index::delete_index));
        table.insert(String::from("inspect_table"), ProgramContext::from_function(None, "inspect_table", table::inspect_table));
        table.insert(String::from("insert"), ProgramContext::from_function(None, "insert", insert::insert));
        table.insert(String::from("select"), ProgramContext::from_function(None, "select", select::select));
        table.insert(String::from("yank"), ProgramContext::from_function(None, "yank", yank::yank));

        table.insert(String::from("random"), ProgramContext::from_function(None, "random", data::random));
        table.insert(String::from("random_name"), ProgramContext::from_function(None, "random_name", data::random_name));

        table.insert(String::from("filter_test"), ProgramContext::from_function(None, "filter_test", select::filter_test));
        table
    };
}
