// Writes down what is said in sound files, with the speech recognition of macOS 26, so that
// speak.py and story.py can tell whether every line came out right:
//
//     swiftc -parse-as-library -O hear.swift -o hear && ./hear en_US one.wav two.wav
//
// It prints the name of each file, a tab, and what it understood. With --words before the
// language, each word comes with when it begins and ends and how sure it is, as JSON behind the
// name and the tab. Names nobody can know, such as those of towns, go behind --names, with commas.

import AVFoundation
import Foundation
import Speech

struct Word: Encodable {
    let word: String
    let from: Double
    let to: Double
    let sure: Double
}

struct Heard: Encodable {
    let text: String
    let words: [Word]
    /// What it might have been as well.
    let others: [String]
}

@main struct Hear {
    static func main() async {
        var words = Array(CommandLine.arguments.dropFirst())
        let exactly = words.first == "--words"
        if exactly { words.removeFirst() }
        var names: [String] = []
        if words.first == "--names", words.count > 1 {
            names = words[1].split(separator: ",").map(String.init)
            words.removeFirst(2)
        }
        guard words.count > 1 else { return }
        let locale = Locale(identifier: words.removeFirst())
        for path in words {
            do {
                let heard = try await listen(URL(fileURLWithPath: path), locale, names, exactly)
                if exactly {
                    let encoder = JSONEncoder()
                    encoder.outputFormatting = .withoutEscapingSlashes
                    print("\(path)\t\(String(decoding: try encoder.encode(heard), as: UTF8.self))")
                } else {
                    print("\(path)\t\(heard.text)")
                }
            } catch {
                print("\(path)\tERROR \(error)")
            }
        }
    }

    static func listen(_ path: URL, _ locale: Locale, _ names: [String], _ exactly: Bool) async throws -> Heard {
        let transcriber = exactly
            ? SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [.alternativeTranscriptions],
                                attributeOptions: [.audioTimeRange, .transcriptionConfidence])
            : SpeechTranscriber(locale: locale, preset: .transcription)
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        if !names.isEmpty {
            let context = AnalysisContext()
            context.contextualStrings[.general] = names
            try await analyzer.setContext(context)
        }
        let file = try AVAudioFile(forReading: path)
        async let all = transcriber.results.reduce(into: [SpeechTranscriber.Result]()) { $0.append($1) }
        if let last = try await analyzer.analyzeSequence(from: file) {
            try await analyzer.finalizeAndFinish(through: last)
        } else {
            await analyzer.cancelAndFinishNow()
        }
        let results = try await all
        let text = results.map { String($0.text.characters) }.joined().trimmingCharacters(in: .whitespacesAndNewlines)
        var words: [Word] = []
        for run in results.flatMap({ result in result.text.runs.map { (result.text, $0) } }) {
            let word = String(run.0[run.1.range].characters).trimmingCharacters(in: .whitespacesAndNewlines)
            guard !word.isEmpty, let time = run.1.audioTimeRange else { continue }
            words.append(Word(word: word, from: time.start.seconds, to: time.end.seconds, sure: run.1.transcriptionConfidence ?? 0))
        }
        // Of what else it might have been, everything that belongs to one place in the file.
        let others = results.count == 1 ? results[0].alternatives.map { String($0.characters).trimmingCharacters(in: .whitespacesAndNewlines) } : []
        return Heard(text: text, words: words, others: others)
    }
}
