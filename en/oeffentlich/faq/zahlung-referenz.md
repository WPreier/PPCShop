> English version · [German source](../../../oeffentlich/faq/zahlung-referenz.md)

# Payment: document number and payment reference

## F-ZA-01 What is the payment reference on my invoice?

*As of 9.12.2026*

Every invoice has an **invoice number** such as `RE-2027-000001` and below it a **payment reference** of 16 digits, for example:

**9382 6920 2700 0001**

When you make a bank transfer, please enter exactly this payment reference as the **remittance information** or **payment reference**. You may leave out the spaces. If you scan the QR code on the invoice with your banking app, it is already filled in.

You will also see the same payment reference on your bank statement for a SEPA direct debit and on your credit card statement.

## F-ZA-02 Why only digits?

*As of 9.12.2026*

Some banking apps and card statements change letters and hyphens or leave them out. Digits always arrive unchanged. This lets us match your payment to the right invoice at once, without having to ask you.

## F-ZA-03 How is the payment reference built?

*As of 9.12.2026*

The payment reference is the invoice number written in digits only, with a **check number** in front. Using invoice `RE-2027-000001` as an example:

1. The two letters are replaced by their number in the computer character set ASCII: **R = 82**, **E = 69**.
2. Then come the year **2027** and the number **000001**: `82692027000001`.
3. For the check number we append two zeros (`8269202700000100`), divide by 97 and take the remainder: **5**.
4. The check number is 98 minus this remainder: 98 − 5 = **93**.
5. The check number goes in front: **9382692027000001**.

The letters of the other documents: AN (quotation) = 65 78, AU (order) = 65 85, GU (credit note) = 71 85, LS (delivery note) = 76 83, MA (reminder) = 77 65.

## F-ZA-04 What is the check number for, and how can I check it myself?

*As of 9.12.2026*

The check number reveals typing errors. It is the same method as for your IBAN: a single wrong digit or two swapped neighbouring digits are always detected.

To check it yourself, move the first two digits to the end and divide the number by 97. The remainder must be **1**.

`9382692027000001` → `8269202700000193` → divided by 97 leaves a remainder of **1**: correct.

With a typing error, for example `9382692027000002`, the remainder is different: wrong. We do not match such a payment automatically but look at it by hand. Your money is not lost, it just takes a little longer to match the payment.

## F-ZA-05 I forgot the payment reference or entered it incorrectly. What now?

*As of 9.12.2026*

You do not need to do anything. We then match the payment by amount and name and contact you if anything is unclear. If you have several open invoices, it helps if you write us a short note telling us which invoices you have paid.
