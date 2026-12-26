use crate::sandbox::{Sandbox, assert_has};

/// Cada opção: o valor inicial, um novo valor e como ela aparece depois.
#[test]
fn each_setting_is_saved_and_read_back() {
  let arca = Sandbox::new();
  for (name, initial, value, saved) in [
    ("active-window", "10 min", "30", "30 min"),
    ("private-default", "off", "on", "on"),
    ("sort", "oldest", "due", "due"),
    ("review-weeks", "4", "8", "8"),
    ("cart-limit", "none", "5", "5"),
    ("cart-lifetime", "none", "14", "14 d"),
    ("cart-auto-return", "off", "on", "on"),
  ] {
    assert_eq!(arca.ok(&["config", name]), format!("{name} = {initial}\n"));
    assert_has(&arca.ok(&["config", name, value]), &[&format!("{name} = {saved}\n")]);
    assert_eq!(arca.ok(&["config", name]), format!("{name} = {saved}\n"));
  }
  assert_eq!(arca.ok(&["config", "cart-limit", "none"]), "cart-limit = none\n");
  assert_eq!(arca.ok(&["config", "cart-lifetime", "none"]), "cart-lifetime = none\n");
}

#[test]
fn out_of_range_values_are_refused() {
  let arca = Sandbox::new();
  assert_has(&arca.fails(&["config", "cart-limit", "muitas"]), &["use um número ou none"]);
  for (name, value) in [("active-window", "0"), ("review-weeks", "53"), ("cart-limit", "100"), ("cart-lifetime", "366")] {
    assert_has(&arca.fails(&["config", name, value]), &["error:"]);
  }
}

#[test]
fn passing_the_cart_limit_warns_and_suggests_the_oldest() {
  let arca = Sandbox::new();
  arca.ok(&["config", "cart-limit", "1"]);
  arca.ok(&["add", "Antiga"]);
  assert_has(&arca.ok(&["add", "Nova"]), &["A mais antiga é \"Antiga\"", "arca put-back --id 1"]);
}
