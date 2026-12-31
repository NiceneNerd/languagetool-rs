import java.nio.file.*;
import java.util.*;

import org.languagetool.*;
import org.languagetool.rules.RuleMatch;
import org.languagetool.markup.AnnotatedText;
import org.languagetool.markup.AnnotatedTextBuilder;
import org.languagetool.tools.RuleMatchesAsJsonSerializer;

/**
 * The /v2/check response body of the Java server for each line of a text
 * file, without the HTTP layer: the same JLanguageTool + serializer calls
 * V2TextChecker makes. Usage: LtV2Probe [default|picky] LANG TEXTS OUT
 */
public class LtV2Probe {
  public static void main(String[] args) throws Exception {
    String mode = args[0];
    Language lang = Languages.getLanguageForShortCode(args[1]);
    List<String> lines = Files.readAllLines(Paths.get(args[2]));
    try (var out = Files.newBufferedWriter(Paths.get(args[3]))) {
      JLanguageTool lt = new JLanguageTool(lang);
      JLanguageTool.Level level = mode.equals("picky")
          ? JLanguageTool.Level.PICKY : JLanguageTool.Level.DEFAULT;
      // The response's `detectedLanguage` when a language was given: the
      // premium path of TextChecker passes the given language as detected.
      DetectedLanguage dl = new DetectedLanguage(lang, lang, 0.99999076F, "ngram");
      int n = 0;
      for (String line : lines) {
        AnnotatedText at = new AnnotatedTextBuilder().addText(line).build();
        List<RuleMatch> ms = lt.check(at, true,
            JLanguageTool.ParagraphHandling.NORMAL, null, level);
        RuleMatchesAsJsonSerializer ser = new RuleMatchesAsJsonSerializer(0, lang);
        String json = ser.ruleMatchesToJson2(
            Collections.singletonList(new CheckResults(ms, Collections.emptyList())),
            Collections.emptyList(), at, 40, dl, null, false, JLanguageTool.Mode.ALL);
        out.write(json);
        out.write("\n");
        n++;
      }
      System.err.println("wrote " + n + " responses");
    }
  }
}
