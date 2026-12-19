import opennlp.tools.chunker.*;
import opennlp.tools.util.Sequence;
import java.io.*;

public final class TopKProbe {
  public static void main(String[] args) throws Exception {
    ChunkerME chunker = new ChunkerME(new ChunkerModel(new FileInputStream(args[0] + "/chunker-zip.bin")));
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String line;
    while ((line = in.readLine()) != null) {
      String[] toks = line.split(" ");
      String[] tags = in.readLine().split(" ");
      Sequence[] top = chunker.topKSequences(toks, tags);
      for (Sequence s : top) {
        System.out.println(s.getScore() + "\t" + String.join(" ", s.getOutcomes()));
      }
      System.out.println("----");
    }
  }
}
