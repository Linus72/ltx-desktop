import { useState, type ReactNode } from "react";
import { BookOpen, Info } from "lucide-react";
import { t } from "../../lib/i18n";
import { fmtNum, fmtPct } from "../../lib/format";
import { Dialog } from "../ui";

export type HelpKey =
  | "marginMode"
  | "leverage"
  | "limit"
  | "market"
  | "trigger"
  | "scale"
  | "twap"
  | "tif"
  | "tpsl"
  | "reduceOnly"
  | "value"
  | "margin"
  | "liq"
  | "fee"
  | "rr"
  | "oneClick";

export function helpText(key: HelpKey): string {
  switch (key) {
    case "marginMode":
      return t(
        "Cross: Alle Cross-Positionen teilen sich dein freies Guthaben als Sicherheit. Das fängt Schwankungen besser ab, im schlimmsten Fall steht aber das ganze Guthaben auf dem Spiel. Isolated: Jede Position hat ihre eigene, feste Margin. Wird sie liquidiert, verlierst du höchstens diese Margin.",
      );
    case "leverage":
      return t(
        "Der Hebel bestimmt, wie groß deine Position im Verhältnis zur Margin ist. Bei 10x bewegen 100 USD Margin eine Position von 1.000 USD. Gewinne und Verluste wachsen mit, und der Liquidationspreis rückt näher an den Einstieg.",
      );
    case "limit":
      return t("Du legst den Preis fest. Die Order wird nur zu diesem Preis oder besser ausgeführt und wartet sonst im Orderbuch.");
    case "market":
      return t("Sofort zum besten verfügbaren Preis. Schnell, aber mit Taker-Gebühr, und bei großen Orders kann der Preis etwas abweichen (Slippage).");
    case "trigger":
      return t("Wartet, bis der Markt den Trigger-Preis erreicht, und wird erst dann als Market- oder Limit-Order gesendet. Typisch für Ausbruchs-Einstiege.");
    case "scale":
      return t("Verteilt die Größe auf mehrere Limit-Orders zwischen zwei Preisen. So steigst du gestaffelt ein statt alles zu einem Preis.");
    case "twap":
      return t("Führt die Größe in kleinen Stücken über die gewählte Zeit aus. Für große Orders, die den Preis nicht bewegen sollen.");
    case "tif":
      return t(
        "Gültigkeit der Limit-Order. GTC bleibt im Orderbuch, bis sie ausgeführt oder storniert wird. IOC wird sofort so weit wie möglich ausgeführt, der Rest verfällt. Post-only wird nie sofort ausgeführt, nur ins Orderbuch gestellt, und zahlt so immer die günstigere Maker-Gebühr.",
      );
    case "tpsl":
      return t(
        "Take Profit schließt die Position automatisch im Gewinn, Stop Loss begrenzt den Verlust. Beide liegen als Trigger-Orders direkt bei Hyperliquid und greifen auch, wenn LTX geschlossen ist. Mit „Weiterer TP“ teilst du die Position auf mehrere Take Profits auf.",
      );
    case "reduceOnly":
      return t("Die Order darf eine bestehende Position nur verkleinern oder schließen, nie vergrößern oder umdrehen.");
    case "value":
      return t("Gesamtgröße der Position in USD, also Menge mal Preis.");
    case "margin":
      return t("Der Teil deines Guthabens, der als Sicherheit für die Position gebunden wird: Wert geteilt durch Hebel.");
    case "liq":
      return t(
        "Erreicht der Markt diesen Preis, schließt Hyperliquid die Position zwangsweise und die Margin ist weitgehend verloren. Bei Cross hängt der Wert von deinem gesamten freien Guthaben ab.",
      );
    case "fee":
      return t("Orders, die sofort ausgeführt werden, zahlen die Taker-Gebühr, Orders im Orderbuch die günstigere Maker-Gebühr. Angezeigt ist der Höchstwert.");
    case "rr":
      return t("Wie viel du beim Take Profit gewinnst im Verhältnis zu dem, was du beim Stop Loss verlierst. 1 : 2 heißt doppelt so viel Gewinn wie Verlust.");
    case "oneClick":
      return t("Orders ohne Bestätigungsdialog senden");
  }
}

export function InfoTip({ k, align = "end" }: { k: HelpKey; align?: "start" | "end" }) {
  return (
    <span className="group/tip relative inline-flex">
      <button
        type="button"
        tabIndex={0}
        aria-label={helpText(k)}
        onClick={(e) => e.preventDefault()}
        className="text-muted hover:text-secondary focus:text-secondary focus:outline-none"
      >
        <Info size={12} strokeWidth={1.75} />
      </button>
      <span
        role="tooltip"
        className={`pointer-events-none invisible absolute top-full z-50 mt-1.5 w-60 rounded-control border border-strong bg-elevated p-2 text-left text-label font-normal leading-4 text-secondary opacity-0 shadow-lg transition-opacity group-hover/tip:visible group-hover/tip:opacity-100 group-focus-within/tip:visible group-focus-within/tip:opacity-100 ${
          align === "end" ? "right-0" : "left-0"
        }`}
      >
        {helpText(k)}
      </span>
    </span>
  );
}

export function Labeled({ k, children, align }: { k: HelpKey; children: ReactNode; align?: "start" | "end" }) {
  return (
    <span className="inline-flex items-center gap-1">
      {children}
      <InfoTip k={k} align={align} />
    </span>
  );
}

export function signed(s: string | null | undefined): string {
  if (s == null) return "–";
  const pos = !s.startsWith("-") && /[1-9]/.test(s);
  return `${pos ? "+" : ""}${fmtNum(s, 2)}`;
}

export function signedUsd(s: string | null | undefined): string {
  return s == null ? "–" : `${signed(s)} USD`;
}

export function Outcome({ label, pnl, roe }: { label: string; pnl: string | null | undefined; roe?: string | null }) {
  if (pnl == null) return null;
  const tone = pnl.startsWith("-") ? "text-short" : "text-long";
  return (
    <div className="flex items-center justify-between text-label">
      <span className="text-muted">{label}</span>
      <span className={`tnum ${tone}`}>
        {signedUsd(pnl)}
        {roe != null && <span className="opacity-70"> ({fmtPct(roe, 1)})</span>}
      </span>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1.5">
      <h3 className="text-data font-semibold text-primary">{title}</h3>
      {children}
    </section>
  );
}

function Term({ name, children }: { name: string; children: ReactNode }) {
  return (
    <p className="text-data leading-5 text-secondary">
      <span className="font-medium text-primary">{name}: </span>
      {children}
    </p>
  );
}

export function OrderGuide({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title={t("So funktioniert eine Order")} onClose={onClose} width={580}>
      <div className="-mr-2 flex max-h-[68vh] flex-col gap-4 overflow-y-auto pr-2">
        <Section title={t("Das Wichtigste in Kürze")}>
          <p className="text-data leading-5 text-secondary">
            {t(
              "Bei Perps kaufst du keinen Coin, sondern setzt mit Hebel auf steigende (Long) oder fallende (Short) Kurse. Du hinterlegst Margin als Sicherheit, Gewinne und Verluste werden in USDC abgerechnet.",
            )}
          </p>
          <div className="rounded-control border border-hairline bg-panel p-2.5 text-data leading-5 text-secondary">
            <span className="font-medium text-primary">{t("Beispiel")}: </span>
            {t(
              "100 USD Margin mit 10x Hebel ergeben eine Position von 1.000 USD. Steigt der Kurs um 1 %, gewinnst du 10 USD, also 10 % auf deine Margin. Fällt er um 1 %, verlierst du 10 USD. Fällt er um fast 10 %, wird die Position liquidiert. Der genaue Wert hängt vom Markt ab.",
            )}
          </div>
        </Section>
        <Section title={t("So eröffnest du einen Trade")}>
          <ol className="flex list-decimal flex-col gap-1 pl-5 text-data leading-5 text-secondary">
            <li>{t("Margin-Modus und Hebel wählen. Für den Anfang: Isolated und ein niedriger Hebel.")}</li>
            <li>{t("Ordertyp wählen. Limit, wenn du einen Preis vorgeben willst, Market für sofort.")}</li>
            <li>{t("Größe eingeben oder mit dem Regler einen Anteil deines Guthabens wählen.")}</li>
            <li>{t("TP/SL einschalten und Preise setzen. Darunter siehst du, wie viel du gewinnst oder verlierst.")}</li>
            <li>{t("Long, wenn du auf steigende Kurse setzt, Short für fallende.")}</li>
            <li>{t("Unten unter Positionen änderst du TP/SL oder schließt ganz oder teilweise.")}</li>
          </ol>
        </Section>
        <Section title={t("Margin-Modus")}>
          <Term name="Cross">
            {t("Alle Cross-Positionen teilen sich dein freies Guthaben als Sicherheit. Das fängt Schwankungen besser ab, im schlimmsten Fall steht aber das ganze Guthaben auf dem Spiel.")}
          </Term>
          <Term name="Isolated">
            {t("Jede Position hat ihre eigene, feste Margin. Wird sie liquidiert, verlierst du höchstens diese Margin, der Rest deines Guthabens bleibt unberührt. Margin kannst du nachträglich hinzufügen.")}
          </Term>
          <Term name={t("Hebel")}>{helpText("leverage")}</Term>
        </Section>
        <Section title={t("Ordertypen")}>
          <Term name="Limit">{helpText("limit")}</Term>
          <Term name="Market">{helpText("market")}</Term>
          <Term name="Trigger">
            {t(
              "Wartet, bis der Markt den Trigger-Preis erreicht, und wird erst dann gesendet. Stop Market und Stop Limit lösen aus, wenn der Kurs gegen dich läuft, Take Profit Market und Take Profit Limit, wenn er für dich läuft.",
            )}
          </Term>
          <Term name="Scale">{helpText("scale")}</Term>
          <Term name="TWAP">{helpText("twap")}</Term>
        </Section>
        <Section title={t("Gültigkeit einer Limit-Order")}>
          <Term name="GTC">{t("Good till cancelled: bleibt im Orderbuch, bis sie ausgeführt oder von dir storniert wird.")}</Term>
          <Term name="IOC">{t("Immediate or cancel: wird sofort so weit wie möglich ausgeführt, der Rest verfällt.")}</Term>
          <Term name="Post-only">{t("Wird nur ins Orderbuch gestellt und nie sofort ausgeführt. Damit zahlst du immer die günstigere Maker-Gebühr.")}</Term>
        </Section>
        <Section title={t("Absichern")}>
          <Term name="Take Profit / Stop Loss">{helpText("tpsl")}</Term>
          <Term name={t("Mehrere TPs")}>
            {t(
              "Mit „Weiterer TP“ verteilst du die Position auf bis zu fünf Take Profits. Jeder schließt seinen Anteil, zum Beispiel 50 % bei TP 1 und 50 % bei TP 2. So sicherst du früh einen Teil des Gewinns und lässt den Rest weiterlaufen. Der Stop-Loss gilt immer für die ganze verbleibende Position. Bei einer Limit-Order setzt LTX die TPs, sobald sie ausgeführt ist, dafür muss LTX bis dahin offen sein.",
            )}
          </Term>
          <Term name="Reduce-only">{helpText("reduceOnly")}</Term>
          <Term name={t("Chance zu Risiko")}>{helpText("rr")}</Term>
          <Term name={t("Liquidation")}>{helpText("liq")}</Term>
        </Section>
        <Section title={t("Kosten")}>
          <Term name={t("Gebühren")}>{helpText("fee")}</Term>
          <Term name="Funding">
            {t("Wird jede Stunde zwischen Long und Short verrechnet. Je nach Marktlage zahlst du oder bekommst etwas. Bei langen Haltezeiten verändert das deine Margin.")}
          </Term>
        </Section>
      </div>
    </Dialog>
  );
}

export function GuideButton() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        title={t("So funktioniert eine Order")}
        className="flex items-center gap-1 pb-1.5 text-secondary hover:text-primary"
      >
        <BookOpen size={12} strokeWidth={1.75} />
        <span className="hidden @min-[400px]:inline">{t("Erklärung")}</span>
      </button>
      {open && <OrderGuide onClose={() => setOpen(false)} />}
    </>
  );
}
