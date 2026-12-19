import org.languagetool.*;
import java.io.*;

public final class FlagProbe {
  public static void main(String[] args) throws Exception {
    Language lang = Languages.getLanguageForShortCode("en-US");
    JLanguageTool lt = new JLanguageTool(lang);
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty()) continue;
      for (AnalyzedSentence s : lt.analyzeText(line)) {
        StringBuilder sb = new StringBuilder();
        for (AnalyzedTokenReadings t : s.getTokens()) {
          sb.append('[').append(t.getToken())
            .append(" ig=").append(t.isIgnoredBySpeller())
            .append(" imm=").append(t.isImmunized()).append(']');
        }
        System.out.println(sb);
      }
    }
  }
}
