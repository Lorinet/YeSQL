use std::sync::{Arc, Mutex};
use yesql_server;
use yesql_server::database::data::Data;
use yesql_server::script::executor::{run_query, ProgramContext};

// homework for the machine
#[test]
fn arithmetic_operations_test() {
    let context = Arc::new(Mutex::new(ProgramContext::default()));
    assert_eq!(run_query(context.clone(), "5 + 3 * 2").unwrap(), Data::Integer(Some(11)));
    assert_eq!(run_query(context.clone(), "(10 - 4) / 3").unwrap(), Data::Integer(Some(2)));
    assert_eq!(run_query(context.clone(), "15 % 7 + 1").unwrap(), Data::Integer(Some(2)));
    assert_eq!(run_query(context.clone(), "2 * (6 + 9) - 12").unwrap(), Data::Integer(Some(18)));
    assert_eq!(run_query(context.clone(), "20 / (5 - 1) * 3").unwrap(), Data::Integer(Some(15)));
    assert_eq!(run_query(context.clone(), "((8 + 2) * 4) / (15 - 10)").unwrap(), Data::Integer(Some(8)));
    assert_eq!(run_query(context.clone(), "100 - 50 + 25 * 2 / 5").unwrap(), Data::Integer(Some(60)));
    assert_eq!(run_query(context.clone(), "(7 % 3) + (11 % 4) - 1").unwrap(), Data::Integer(Some(3)));
    assert_eq!(run_query(context.clone(), "((1 + 2) * (3 - 1)) % 5 + 6").unwrap(), Data::Integer(Some(7)));
    assert_eq!(run_query(context.clone(), "(100 / 10 - 5) * (2 + 8 % 3)").unwrap(), Data::Integer(Some(20)));
    assert_eq!(run_query(context.clone(), "(-5 + 3 * (-2)) * ((10 / -2) - 7)").unwrap(), Data::Integer(Some(132)));
    assert_eq!(run_query(context.clone(), "(((-10 - 4) / -3) + 2) * ((-5 + 1) / -2)").unwrap(), Data::Integer(Some(12)));
    assert_eq!(run_query(context.clone(), "(-15 % 7 + (-1)) * ((2 * (-6 + 9)) - (-12))").unwrap(), Data::Integer(Some(-36)));
    assert_eq!(run_query(context.clone(), "(((-20 / (5 - (-1))) * 3) + 10) / (-2)").unwrap(), Data::Integer(Some(0)));
    assert_eq!(run_query(context.clone(), "((-100 - (-50)) + 25 * (-2) / 5) * ((7 % -3) + (-11 % 4) - (-1))").unwrap(), Data::Integer(Some(60)));
    assert_eq!(run_query(context.clone(), "((1 + (-2)) * (3 - (-1))) % (-5 + 6) + ((8 + (-2)) * -4) / (15 - 10)").unwrap(), Data::Integer(Some(-4)));
    assert_eq!(run_query(context.clone(), "(-100 / 10 - (-5)) * (2 + (-8) % 3) + ((-20 / (5 - (-1))) * 3)").unwrap(), Data::Integer(Some(-9)));
    assert_eq!(run_query(context.clone(), "(((-5 * (3 + (-2))) - (10 / -2)) + 7) * (((-10 - 4) / -3) + 2) * ((-5 + 1) / -2)").unwrap(), Data::Integer(Some(84)));
    assert_eq!(run_query(context.clone(), "(((((-10 - 4) / -3) * 2) % (-5 + 1)) + (-15 % 7 + (-1))) * ((2 * (-6 + 9)) - (-12))").unwrap(), Data::Integer(Some(-36)));
    assert_eq!(run_query(context.clone(), "(((((-20 / (5 - (-1))) * 3) + 10) / (-2)) + ((-100 - (-50)) + 25 * (-2) / 5)) * ((7 % -3) + (-11 % 4) - (-1))").unwrap(), Data::Integer(Some(60)));
    assert_eq!(run_query(context.clone(), "(-5 & 3) | (10 ^ -2)").unwrap(), Data::Integer(Some(-9)));
    assert_eq!(run_query(context.clone(), "(((-10 >> 2) & 4) ^ -3) + 1").unwrap(), Data::Integer(Some(-6)));
    assert_eq!(run_query(context.clone(), "-15 | (7 << 1) & (-12 >> 2)").unwrap(), Data::Integer(Some(-3)));
    assert_eq!(run_query(context.clone(), "(2 ^ (-6 | 9)) << (12 % 5)").unwrap(), Data::Integer(Some(-28)));
    assert_eq!(run_query(context.clone(), "(-20 >> 1) ^ ((5 & (-1)) + 2)").unwrap(), Data::Integer(Some(-15)));
    assert_eq!(run_query(context.clone(), "(((8 ^ (-2)) | -4) >> 1) & (15 ^ 10)").unwrap(), Data::Integer(Some(5)));
    assert_eq!(run_query(context.clone(), "-100 & ((-50 >> 3) ^ 10) | (25 << 2)").unwrap(), Data::Integer(Some(-12)));
    assert_eq!(run_query(context.clone(), "((7 | -3) ^ ((-11 & 4) >> 1)) + (-1)").unwrap(), Data::Integer(Some(-4)));
    assert_eq!(run_query(context.clone(), "(((-1 << 2) & (3 ^ (-1))) | -5) ^ (6 >> 1)").unwrap(), Data::Integer(Some(-4)));
    assert_eq!(run_query(context.clone(), "((-100 >> 3) | (-5 & 1)) & ((2 ^ (-8)) << 2)").unwrap(), Data::Integer(Some(-32)));
    assert_eq!(run_query(context.clone(), "2.5 + 3.7 * 1.2 - 0.5").unwrap(), Data::Float(Some(2.5 + 3.7 * 1.2 - 0.5)));
    assert_eq!(run_query(context.clone(), "(10.0 - 4.5) / 2.0 % 1.5").unwrap(), Data::Float(Some((10.0 - 4.5) / 2.0 % 1.5)));
    assert_eq!(run_query(context.clone(), "-1.0 * (5.0 + -2.5) / 0.2").unwrap(), Data::Float(Some(-1.0 * (5.0 + -2.5) / 0.2)));
    assert_eq!(run_query(context.clone(), "15.0 / (3.0 * 2.5) + 1.0 % 0.7").unwrap(), Data::Float(Some(15.0 / (3.0 * 2.5) + 1.0 % 0.7)));
    assert_eq!(run_query(context.clone(), "(7.8 - 3.1) * 0.5 - (1.5 / -4.0)").unwrap(), Data::Float(Some((7.8 - 3.1) * 0.5 - (1.5 / -4.0))));
    assert_eq!(run_query(context.clone(), "(-2.0 + 5.0) % 2.0 * (6.0 / 3.0)").unwrap(), Data::Float(Some((-2.0 + 5.0) % 2.0 * (6.0 / 3.0))));
    assert_eq!(run_query(context.clone(), "10.0 / (2.0 + 3.0) - 1.0 + 4.0 % 3.0").unwrap(), Data::Float(Some(10.0 / (2.0 + 3.0) - 1.0 + 4.0 % 3.0)));
    assert_eq!(run_query(context.clone(), "(9.9 / 3.0) + (2.1 * 1.1) % 0.5 - 1.0").unwrap(), Data::Float(Some((9.9 / 3.0) + (2.1 * 1.1) % 0.5 - 1.0)));
    assert_eq!(run_query(context.clone(), "(-4.0 * 0.5) % 1.0 - (7.0 / -2.0)").unwrap(), Data::Float(Some((-4.0 * 0.5) % 1.0 - (7.0 / -2.0))));
    assert_eq!(run_query(context.clone(), "(12.0 - 6.0) / (1.5 + 0.5) * 2.0 % 3.0").unwrap(), Data::Float(Some((12.0 - 6.0) / (1.5 + 0.5) * 2.0 % 3.0)));
}