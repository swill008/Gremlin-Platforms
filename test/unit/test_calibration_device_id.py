"""Calibration's History filter asks the window's list for the device's id
key (08 S43, D-03-DEVICE-FOLDERS): deviceIdOf gives the id key History
entries hold, "" for an unknown row."""

from gremlin.modules import calibration, store


def test_device_id_of_gives_the_rows_id_key(monkeypatch, qapp) -> None:  # noqa: ANN001
    import rust_calibration  # pyright: ignore[reportMissingImports]  (test/)

    guid = "{6F1D2B61-D5A0-11CF-BFC7-444553540000}"
    rows = [{
        "key": "pJoy Pro", "name": "pJoy Pro", "guid": guid, "slug": "pjoy_pro",
        "path": "", "rebind": False,
    }]
    monkeypatch.setattr(calibration, "_source_modules", lambda: rows)
    model = rust_calibration.Sticks()
    assert model.device_id_of("pjoy pro") == store.id_key("pJoy Pro", guid)
    assert model.device_id_of("nothing") == ""
