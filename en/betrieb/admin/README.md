> English machine translation for review · Co-author OpenAI Codex · [German source](../../../betrieb/admin/README.md)

# Internal passkey sample · 20.12.2026

Co-author: OpenAI Codex

The surface is running separately https://admin.shoplab.ppc.at:19443/ and stays separate from the public shop. Only index.html, sprachen.js, admin.js and the article template are passed to Seda. SeDat removes the prefix /api before forwarding to the local Rust API.

Migrate an empty temporary database for the test, set up a test account with ppc-admin and create the first account and only this test instance with RP-ID admin.example.test and Origin https://admin.example.test to provide a SSH tunnel at 127.0.0.1:19865. To be used exclusively for the SHOPLAB_PROBE process variable. Run node operation/admin/test.cjs with Edge and playwright-core in node search path. Then exit tunnel and test instance and remove the disposable database.

The test provides the browser origin via Playwright. A virtual CTAP2 key registers and logs in the test account. The real API checks the login. The test reads the account level and logs the session. Browser memory remains empty. The sample does not prove any real hardware or the protection of a productive admin origin. The real hardware must be checked at the personal facility.

## Draft Articles

The surface also requires /article-v1.csv from docs/ templates and the two authenticated endpoints GET /v1/article and POST /v1/article/design. The list shows a maximum of 100 current articles including gross cent, physical inventory without deduction of reservations and number of images. No upload and no change in price or stock. The CSV preview processes exactly one line in pieces with an integer tax rate. The source number is displayed, but not permanently assigned. Therefore, no release for mass imports. Internal number and existing master data shall be specified separately. The A001 model number remains blocked. Storage as a design requires level 2 and a reason. Specialized event, admin action and installation are in the same transaction.

Before the browser sample, create the following test master data only in the empty throwaway database.

```sql
INSERT INTO katalog.hersteller (id,name,land) VALUES ('probe','Probe','AT');
INSERT INTO katalog.artikelgruppe (id,name,aufschlag_bp,mindestaufschlag_bp)
VALUES ('kabel','Kabel',2000,500);
```

The browser sample also tests the write-free preview, the rejection of the sample number and several lines, rollback if there is no reason, one-time installation, duplicate and session end. The CSV file is delivered separately on the internal host.
