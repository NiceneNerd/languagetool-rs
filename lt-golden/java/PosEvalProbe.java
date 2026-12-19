import opennlp.tools.postag.*;
import opennlp.tools.ml.model.AbstractModel;
import java.io.*;

/** Print the POS eval distribution for index 0 of the first input line. */
public final class PosEvalProbe {
  public static void main(String[] args) throws Exception {
    POSModel model = new POSModel(new FileInputStream(args[0] + "/pos-zip.bin"));
    POSTaggerME tagger = new POSTaggerME(model);
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String line = in.readLine();
    String[] tokens = line.split(" ");
    POSContextGenerator cg = ((POSTaggerFactory) model.getFactory()).getPOSContextGenerator(3);
    // reach the context generator the same way POSTaggerME does:
    String[] context = cg.getContext(0, tokens, new String[tokens.length], null);
    System.err.println("context: " + String.join(" ", context));
    opennlp.tools.ml.model.MaxentModel posModel = model.getPosModel();
    double[] probs = posModel.eval(context);
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < probs.length; i++) {
      sb.append(model.getPosModel().getOutcome(i)).append('=').append(probs[i]).append('\n');
    }
    System.out.print(sb);
  }
}
