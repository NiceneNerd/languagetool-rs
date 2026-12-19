import opennlp.tools.postag.*;
import opennlp.tools.util.Sequence;
import java.io.*;

public final class PosTopKProbe {
  public static void main(String[] args) throws Exception {
    POSTaggerME tagger = new POSTaggerME(new POSModel(new FileInputStream(args[0] + "/pos-zip.bin")));
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String line;
    while ((line = in.readLine()) != null) {
      String[] toks = line.split(" ");
      Sequence[] top = tagger.topKSequences(toks);
      for (Sequence s : top) {
        System.out.println(s.getScore() + "\t" + String.join(" ", s.getOutcomes()));
      }
      System.out.println("----");
    }
  }
}
