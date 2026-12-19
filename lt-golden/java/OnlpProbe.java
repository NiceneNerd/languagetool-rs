import opennlp.tools.tokenize.TokenizerME;
import opennlp.tools.tokenize.TokenizerModel;
import opennlp.tools.postag.POSTaggerME;
import opennlp.tools.postag.POSModel;
import opennlp.tools.chunker.ChunkerME;
import opennlp.tools.chunker.ChunkerModel;

import java.io.FileInputStream;

/** Probe: the OpenNLP stages of EnglishChunker, printing token/pos/chunk per line. */
public final class OnlpProbe {
  public static void main(String[] args) throws Exception {
    String models = args[0];
    TokenizerME tokenizer = new TokenizerME(new TokenizerModel(new FileInputStream(models + "/en-token-orig.bin")));
    POSTaggerME tagger = new POSTaggerME(new POSModel(new FileInputStream(models + "/pos-zip.bin")));
    ChunkerME chunker = new ChunkerME(new ChunkerModel(new FileInputStream(models + "/chunker-zip.bin")));
    java.io.BufferedReader in = new java.io.BufferedReader(new java.io.InputStreamReader(System.in, "UTF-8"));
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty()) continue;
      String clean = line.replace('’', '\'');
      String[] tokens = tokenizer.tokenize(clean);
      String[] pos = tagger.tag(tokens);
      String[] chunks = chunker.chunk(tokens, pos);
      StringBuilder sb = new StringBuilder();
      for (int i = 0; i < tokens.length; i++) {
        if (i > 0) sb.append(' ');
        sb.append(tokens[i]).append('|').append(pos[i]).append('|').append(chunks[i]);
      }
      System.out.println(sb);
    }
  }
}
