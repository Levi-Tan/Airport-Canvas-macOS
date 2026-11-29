// SPDX-License-Identifier: GPL-3.0-only
import Foundation

func L(_ key: String) -> String {
  let language = UserDefaults.standard.string(forKey: "language") ?? "zh-Hans"
  guard let path = Bundle.main.path(forResource: language, ofType: "lproj"),
    let bundle = Bundle(path: path)
  else { return key }
  return bundle.localizedString(forKey: key, value: key, table: nil)
}
let defaultKeys: [String: String] = [
  "select": "v", "nodes": "n", "RUNWAY": "r", "TAXIWAY": "t", "fit": "f",
]
func drawingKeys() -> [String: String] {
  UserDefaults.standard.dictionary(forKey: "drawingKeys") as? [String: String] ?? defaultKeys
}
