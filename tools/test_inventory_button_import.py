#!/usr/bin/env python3
import unittest
from import_inventory_buttons import extract_buttons


class ImportTest(unittest.TestCase):
    def test_import_only_requested_button_fields_and_never_storage(self):
        source = {
            "inventory": {"controls": {"inventoryButtons": {
                "enabled": True,
                "settings": {"clickType": "MOUSE_DOWN"},
                "details": {"tooltipDelay": 600},
                "buttons": [{"x": 4, "y": -19, "icon": "skyblock:WITHER_GOGGLES",
                             "command": "wardrobe", "scale": 1.0,
                             "playerInvOnly": False, "anchorBottom": False,
                             "private_unrelated": "must not export"}],
            }}},
            "private_storage": {"must_not_export": True},
        }
        result = extract_buttons(source)
        self.assertEqual(result["settings"], {"clickType": "MOUSE_DOWN"})
        self.assertEqual(result["details"], {"tooltipDelay": 600})
        self.assertEqual(result["buttons"][0]["command"], "wardrobe")
        self.assertNotIn("private_unrelated", result["buttons"][0])
        self.assertNotIn("private_storage", result)


if __name__ == "__main__":
    unittest.main()
