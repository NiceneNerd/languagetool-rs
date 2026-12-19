import org.languagetool.*;
import org.languagetool.tagging.disambiguation.rules.XmlRuleDisambiguator;
import org.languagetool.rules.patterns.RuleSet;
import org.languagetool.rules.Rule;
import org.languagetool.AnalyzedSentence;
import org.languagetool.AnalyzedTokenReadings;

import java.io.*;
import java.lang.reflect.Field;
import java.util.List;

/** Print which disambiguation rules change the sentence. */
public final class DisambigTrace {
  public static void main(String[] args) throws Exception {
    Language lang = Languages.getLanguageForShortCode("en-US");
    var hybrid = lang.getDisambiguator();
    Field innerF = hybrid.getClass().getDeclaredField("disambiguator");
    innerF.setAccessible(true);
    XmlRuleDisambiguator dis = (XmlRuleDisambiguator) innerF.get(hybrid);
    Field f = XmlRuleDisambiguator.class.getDeclaredField("disambiguationRules");
    f.setAccessible(true);
    RuleSet ruleSet = (RuleSet) f.get(dis);
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty()) continue;
      JLanguageTool lt = new JLanguageTool(lang);
      AnalyzedSentence current = lt.getRawAnalyzedSentence(line);
      for (Rule rule : ruleSet.rulesForSentence(current)) {
        AnalyzedSentence after = ((org.languagetool.tagging.disambiguation.rules.DisambiguationPatternRule) rule)
            .replace(current);
        String[] before = simplify(current.getTokens());
        String[] afterS = simplify(after.getTokens());
        if (!java.util.Arrays.equals(afterS, before)) {
          StringBuilder changed = new StringBuilder();
          for (int i = 0; i < before.length && i < afterS.length; i++) {
            if (!before[i].equals(afterS[i])) {
              changed.append(' ').append(after.getTokens()[i].getToken()).append(" -> ").append(afterS[i]);
            }
          }
          System.out.println("CHANGED by " + rule.getFullId() + ":" + changed);
          current = after;
        }
      }
      System.out.println("== done: " + line);
    }
  }

  private static String[] simplify(AnalyzedTokenReadings[] toks) {
    String[] out = new String[toks.length];
    for (int i = 0; i < toks.length; i++) {
      StringBuilder sb = new StringBuilder();
      for (var r : toks[i].getReadings()) {
        sb.append(r.getLemma()).append('/').append(r.getPOSTag()).append(';');
      }
      out[i] = sb.toString();
    }
    return out;
  }
}
