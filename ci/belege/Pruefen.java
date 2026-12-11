// Prüft E-Rechnungen gegen XML-Schema und Schematron (ci/belege-pruefen.sh).
//
//   java -cp "<lib>/*" Pruefen.java xsd <xml> <xsd> [<xsd> …]
//   java -cp "<lib>/*" Pruefen.java sch <xml> <xslt>
//
// xsd: alle Schemadateien werden zusammen geladen, damit Importe ohne
// schemaLocation (UBL 2.1 aus ph-ubl21) über den Namensraum aufgelöst werden.
// sch: die vorübersetzten Schematron-Regeln (XSLT 2.0, Saxon-HE) laufen über
// die Datei; jede fehlgeschlagene Regel mit flag="fatal" oder "error" ist ein
// Fehler, "warning" wird nur gemeldet. Rückgabe 0 = in Ordnung.

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.Source;
import javax.xml.transform.Transformer;
import javax.xml.transform.dom.DOMResult;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.NodeList;

public class Pruefen {
    static final String SVRL = "http://purl.oclc.org/dsdl/svrl";

    public static void main(String[] a) throws Exception {
        if (a.length < 3) {
            System.err.println("Aufruf: xsd <xml> <xsd>… | sch <xml> <xslt>");
            System.exit(2);
        }
        File xml = new File(a[1]);
        int fehler = switch (a[0]) {
            case "xsd" -> xsd(xml, a);
            case "sch" -> sch(xml, new File(a[2]));
            default -> 2;
        };
        System.exit(fehler == 0 ? 0 : 1);
    }

    static int xsd(File xml, String[] a) {
        try {
            SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
            List<Source> quellen = new ArrayList<>();
            for (int i = 2; i < a.length; i++) {
                quellen.add(new StreamSource(new File(a[i])));
            }
            Schema s = f.newSchema(quellen.toArray(new Source[0]));
            s.newValidator().validate(new StreamSource(xml));
            System.out.println("XSD ok: " + xml.getName());
            return 0;
        } catch (Exception e) {
            System.out.println("XSD FEHLER: " + xml.getName() + ": " + e.getMessage());
            return 1;
        }
    }

    static int sch(File xml, File xslt) throws Exception {
        var tf = new net.sf.saxon.TransformerFactoryImpl();
        Transformer t = tf.newTransformer(new StreamSource(xslt));
        DocumentBuilderFactory dbf = DocumentBuilderFactory.newInstance();
        dbf.setNamespaceAware(true);
        Document svrl = dbf.newDocumentBuilder().newDocument();
        t.transform(new StreamSource(xml), new DOMResult(svrl));
        NodeList fa = svrl.getElementsByTagNameNS(SVRL, "failed-assert");
        int fehler = 0;
        for (int i = 0; i < fa.getLength(); i++) {
            Element e = (Element) fa.item(i);
            String flag = e.getAttribute("flag");
            String id = e.getAttribute("id");
            String text = e.getTextContent().trim().replaceAll("\\s+", " ");
            boolean schwer = !flag.equals("warning") && !flag.equals("information");
            if (schwer) {
                fehler++;
            }
            System.out.println((schwer ? "  FEHLER " : "  Hinweis ") + id + " [" + flag + "] "
                    + e.getAttribute("location") + ": " + text);
        }
        System.out.println((fehler == 0 ? "Schematron ok: " : "Schematron FEHLER: ")
                + xml.getName() + " (" + xslt.getName() + ", " + fa.getLength() + " Meldungen)");
        return fehler;
    }
}
