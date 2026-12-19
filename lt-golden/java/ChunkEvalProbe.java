import opennlp.tools.chunker.*;
import opennlp.tools.ml.model.AbstractModel;
import java.io.*;

/** Print chunk eval distributions for the context at index 1 of "Second largest ...". */
public final class ChunkEvalProbe {
  public static void main(String[] args) throws Exception {
    ChunkerME chunker = new ChunkerME(new ChunkerModel(new FileInputStream(args[0] + "/chunker-zip.bin")));
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String[] toks = in.readLine().split(" ");
    String[] tags = in.readLine().split(" ");
    String[] preds = new String[toks.length];
    preds[0] = "B-ADVP";
    DefaultChunkerContextGenerator cg = new DefaultChunkerContextGenerator();
    String[] context = cg.getContext(1, toks, tags, preds);
    System.err.println("context: " + String.join(" ", context));
    // reach the underlying model through the chunker's protected field? use topKSequences instead:
    // simpler: eval through the model held by ChunkerME is not public; rebuild path:
    ChunkerModel cm = new ChunkerModel(new FileInputStream(args[0] + "/chunker-zip.bin"));
    opennlp.tools.ml.model.MaxentModel am = cm.getChunkerModel();
    double[] probs = am.eval(context);
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < probs.length; i++) {
      sb.append(am.getOutcome(i)).append('=').append(probs[i]).append('\n');
    }
    System.out.print(sb);
  }
}
