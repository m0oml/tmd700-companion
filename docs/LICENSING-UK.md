# UK licensing notes for an APRS digipeater (research notes, not legal advice)

Compiled 2026-12-20 from Ofcom's amateur radio guidance (updated 14 Oct 2025) and the RSGB ETCC guide (rev 2.7.2). **Check the current documents before relying on any of this**; the items under "Not yet checked" are open.

## Summary
- An APRS digipeater counts as a **data station**.
- **Under 5 W ERP:** any licence class; no RSGB-allocated call sign needed.
- **5 to 25 W ERP:** Intermediate or Full licence, and a call sign allocated through the RSGB ETCC (self-declaration form on the RSGB site; the certificate arrives in about 36 hours; 3-year review; if not on air the ETCC emails after 90 days and may revoke at 180 days).
- **Over 25 W ERP:** a Notice of Variation (NoV) is needed.
- **Unattended operation:** the licence number must be displayed on the equipment, and the licensee must show reasonable steps to avoid undue interference. The notice of coordination applies. 1240-1325 MHz has extra clearance rules.
- **Call-sign series:** `MB7U+2` letters are for APRS iGates and digipeaters; `MB0+3 letters` can be used for any station type, is intended for experimental and temporary systems, and may be permanent. Suffixes cannot start with Q or Z.
- The D700's built-in TNC can digipeat (menu 3-K, 3-L UIDIGI; path aliases).

## Not yet checked
- The ETCC guide's frequency annex for 144.800 MHz (APRS in the UK) and any local band-plan limits.
- The ERP calculation for the actual setup (radio power, feeder loss, antenna gain). A 50 W radio into an antenna with gain can exceed 25 W ERP.
- Whether the MB0 route or an MB7U call sign is the better fit for a coverage-test digipeater that may become something else.

## Notes
- Operation on a dummy load needs no coverage permission; on-air tests need the station licence conditions above.
