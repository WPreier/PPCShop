> English machine translation for review · Co-author OpenAI Codex · [German source](../../../oeffentlich/faq/zahlung-referenz.md)

# Payment: receipt number and payment reference

## F-ZA-01 What is the payment reference on my invoice?

==References==

Each invoice has a **Invoice number** how `RE-2027-000001` and of which a **Payment reference** from 16 digits, for example:

**9382 6920 2700 0001**

Please enter this payment reference as **Purpose** or **Payment reference** an. You may leave the spaces out. If you scan the QR code on the invoice with your banking app, it is already registered.

You can also see the same payment reference on your statement of account with a SEPA direct debit and on your credit card statement.

## F-ZA-02 Why only numbers?

==References==

Some banking apps and card statements change letters and hyphens or leave them away. Numbers always arrive unchanged. This way we can assign your payment immediately and without questioning the correct invoice.

## F-ZA-03 How is the payment reference structured?

==References==

The payment reference is the invoice number, written only in digits, with a **Test number** before. Example of the invoice `RE-2027-000001`:

1. The two letters are replaced by their number in the computer character set ASCII: **R = 82**, **E = 69**.
2. Behind it come the year **2027** and the number **000001**: `82692027000001`.
3. For the test number we attach two zeros (`8269202700000100`), divide by 97 and take the rest: **5**.
4. The test number is 98 minus this remainder: 98 − 5 = **93**.
5. The check digit comes forward: **9382692027000001**.

The letters of the other documents: AN (offer) = 65 78, AU (order) = 65 85, GU (credit) = 71 85, LS (delivery note) = 76 83, MA (remark) = 77 65.

## Q-ZA-04 Why the check digit, and how do I check it myself?

==References==

The check digit reveals typos. It is the same procedure as your IBAN: a wrong number or two swapped digits always stand out side by side.

Check yourself: End the first two digits and divide the number by 97. The rest must be: **1** and

`9382692027000001` → `8269202700000193` → divided by 97 remains rest **1**: right.

With a typo, for example `9382692027000002`"Another rest remains: wrong. We do not automatically assign such a payment, but look at it by hand. Your money will not be lost, the assignment will only take a little longer.

## F-ZA-05 I forgot the payment reference or entered it wrong. What now?

==References==

Nothing more. We then assign the payment by amount and name and report if something is unclear. For several open bills, it helps if you briefly write us which bills you have paid.
