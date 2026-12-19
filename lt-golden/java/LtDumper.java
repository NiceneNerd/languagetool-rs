import org.languagetool.AnalyzedSentence;
import org.languagetool.AnalyzedTokenReadings;
import org.languagetool.JLanguageTool;
import org.languagetool.Language;
import org.languagetool.Languages;
import org.languagetool.rules.RuleMatch;
import org.languagetool.tokenizers.SentenceTokenizer;
import org.languagetool.tokenizers.Tokenizer;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/**
 * Reference dumper: runs the Java LanguageTool engine over input files and emits
 * normalized JSON, used by the lt-golden crate to diff the Rust port against Java.
 *
 * Usage: LtDumper <tokens|analyze|check> <lang-code> <file...>
 */
public final class LtDumper {

  public static void main(String[] args) throws IOException {
    PrintStream out = new PrintStream(System.out, true, StandardCharsets.UTF_8);
    String mode = args[0];
    Language lang = Languages.getLanguageForShortCode(args[1]);
    StringBuilder sb = new StringBuilder("[");
    for (int i = 2; i < args.length; i++) {
      if (i > 2) {
        sb.append(',');
      }
      String text = Files.readString(Path.of(args[i]), StandardCharsets.UTF_8);
      switch (mode) {
        case "tokens" -> sb.append(dumpTokens(lang, args[i], text));
        case "analyze" -> sb.append(dumpAnalyze(lang, args[i], text));
        case "check" -> sb.append(dumpCheck(lang, args[i], text));
        default -> throw new IllegalArgumentException("unknown mode: " + mode);
      }
    }
    sb.append(']');
    out.println(sb);
  }

  private static String dumpTokens(Language lang, String name, String text) throws IOException {
    SentenceTokenizer st = lang.getSentenceTokenizer();
    Tokenizer wt = lang.getWordTokenizer();
    StringBuilder sb = new StringBuilder();
    sb.append("{\"file\":").append(esc(name)).append(",\"sentences\":[");
    List<String> sents = st.tokenize(text);
    for (int s = 0; s < sents.size(); s++) {
      if (s > 0) {
        sb.append(',');
      }
      String sent = sents.get(s);
      sb.append("{\"text\":").append(esc(sent)).append(",\"tokens\":[");
      List<String> toks = wt.tokenize(sent);
      for (int t = 0; t < toks.size(); t++) {
        if (t > 0) {
          sb.append(',');
        }
        sb.append(esc(toks.get(t)));
      }
      sb.append("]}");
    }
    sb.append("]}");
    return sb.toString();
  }

  private static String dumpAnalyze(Language lang, String name, String text) throws IOException {
    JLanguageTool lt = new JLanguageTool(lang);
    List<AnalyzedSentence> sents = lt.analyzeText(text);
    StringBuilder sb = new StringBuilder();
    sb.append("{\"file\":").append(esc(name)).append(",\"sentences\":[");
    for (int s = 0; s < sents.size(); s++) {
      if (s > 0) {
        sb.append(',');
      }
      sb.append(dumpSentence(sents.get(s)));
    }
    sb.append("]}");
    return sb.toString();
  }

  private static String dumpSentence(AnalyzedSentence sentence) {
    StringBuilder sb = new StringBuilder();
    sb.append("{\"text\":").append(esc(sentence.getText()))
      .append(",\"tokens\":[");
    AnalyzedTokenReadings[] toks = sentence.getTokensWithoutWhitespace();
    for (int t = 0; t < toks.length; t++) {
      if (t > 0) {
        sb.append(',');
      }
      AnalyzedTokenReadings atr = toks[t];
      sb.append("{\"token\":").append(esc(atr.getToken()))
        .append(",\"whitespaceBefore\":").append(esc(atr.getWhitespaceBefore()))
        .append(",\"readings\":[");
      for (int r = 0; r < atr.getReadings().size(); r++) {
        if (r > 0) {
          sb.append(',');
        }
        var reading = atr.getReadings().get(r);
        sb.append("{\"lemma\":").append(esc(reading.getLemma()))
          .append(",\"postag\":").append(esc(reading.getPOSTag()))
          .append('}');
      }
      sb.append("],\"chunkTags\":[");
      for (int c = 0; c < atr.getChunkTags().size(); c++) {
        if (c > 0) {
          sb.append(',');
        }
        var ct = atr.getChunkTags().get(c);
        sb.append(esc(ct.getChunkTag()));
      }
      sb.append("],\"isSentStart\":").append(atr.isSentenceStart())
        .append(",\"isSentEnd\":").append(atr.isSentenceEnd())
        .append(",\"isWhitespace\":").append(atr.isWhitespace())
        .append('}');
    }
    sb.append("]}");
    return sb.toString();
  }

  private static String dumpCheck(Language lang, String name, String text) throws IOException {
    JLanguageTool lt = new JLanguageTool(lang);
    List<RuleMatch> matches = lt.check(text);
    StringBuilder sb = new StringBuilder();
    sb.append("{\"file\":").append(esc(name)).append(",\"matches\":[");
    for (int i = 0; i < matches.size(); i++) {
      if (i > 0) {
        sb.append(',');
      }
      RuleMatch m = matches.get(i);
      sb.append("{\"rule\":").append(esc(m.getRule().getFullId()))
        .append(",\"from\":").append(m.getFromPos())
        .append(",\"to\":").append(m.getToPos())
        .append(",\"message\":").append(esc(m.getMessage()))
        .append(",\"shortMessage\":").append(esc(m.getShortMessage()));
      sb.append(",\"replacements\":[");
      List<String> repl = m.getSuggestedReplacements();
      for (int r = 0; r < repl.size(); r++) {
        if (r > 0) {
          sb.append(',');
        }
        sb.append(esc(repl.get(r)));
      }
      sb.append(']');
      var cat = m.getRule().getCategory();
      sb.append(",\"category\":").append(esc(cat.getId().toString()));
      sb.append(",\"type\":").append(m.getType() == null ? "null" : esc(m.getType().toString()));
      sb.append('}');
    }
    sb.append("]}");
    return sb.toString();
  }

  private static String esc(String s) {
    if (s == null) {
      return "null";
    }
    StringBuilder sb = new StringBuilder(s.length() + 2);
    sb.append('"');
    for (int i = 0; i < s.length(); i++) {
      char c = s.charAt(i);
      switch (c) {
        case '"' -> sb.append("\\\"");
        case '\\' -> sb.append("\\\\");
        case '\b' -> sb.append("\\b");
        case '\f' -> sb.append("\\f");
        case '\n' -> sb.append("\\n");
        case '\r' -> sb.append("\\r");
        case '\t' -> sb.append("\\t");
        default -> {
          if (c < 0x20) {
            sb.append(String.format("\\u%04x", (int) c));
          } else {
            sb.append(c);
          }
        }
      }
    }
    sb.append('"');
    return sb.toString();
  }
}
