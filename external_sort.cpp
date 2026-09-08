#include <iostream>
#include <fstream>
#include <string>
#include <vector>
#include <queue>
#include <algorithm>
#include <cstdlib>
#include <stdexcept>

using namespace std;

// 小顶堆节点：用于 K 路归并
struct Node {
    string val;
    int file;          // 来自哪个临时文件
    size_t lineno;     // 该文件内行号，用于稳定区分相同值

    bool operator>(const Node& o) const {
        if (val != o.val) return val > o.val;
        if (file != o.file) return file > o.file;
        return lineno > o.lineno;
    }
};

static vector<string> tmpFiles;

static void writeChunk(const vector<string>& buf, int idx) {
    string fn = "chunk_" + to_string(idx) + ".tmp";
    ofstream fout(fn, ios::binary);
    if (!fout) throw runtime_error("cannot write " + fn);
    for (const auto& s : buf) fout << s << '\n';
    tmpFiles.push_back(fn);
}

// 第 1 阶段：读入 chunk 行，内存排序，落盘为有序临时文件
static void createSortedChunks(const string& inFile, size_t chunkLines) {
    ifstream fin(inFile, ios::binary);
    if (!fin) throw runtime_error("cannot open " + inFile);

    vector<string> buf;
    buf.reserve(chunkLines);
    string line;
    int idx = 0;

    while (getline(fin, line)) {
        buf.push_back(line);
        if (buf.size() >= chunkLines) {
            sort(buf.begin(), buf.end());
            writeChunk(buf, idx++);
            buf.clear();
        }
    }
    if (!buf.empty()) {
        sort(buf.begin(), buf.end());
        writeChunk(buf, idx++);
    }
}

// 第 2 阶段：多路归并所有有序临时文件到输出
static void kWayMerge(const string& outFile) {
    ofstream fout(outFile, ios::binary);
    if (!fout) throw runtime_error("cannot open " + outFile);

    size_t k = tmpFiles.size();
    if (k == 1) {   // 只有一块，直接拷贝
        ifstream fin(tmpFiles[0], ios::binary);
        string line;
        while (getline(fin, line)) fout << line << '\n';
        return;
    }

    vector<ifstream> in(k);
    vector<string> cur(k);
    vector<bool> alive(k, false);

    priority_queue<Node, vector<Node>, greater<Node>> pq;

    for (size_t i = 0; i < k; ++i) {
        in[i].open(tmpFiles[i], ios::binary);
        if (!in[i]) throw runtime_error("cannot open " + tmpFiles[i]);
        if (getline(in[i], cur[i])) {
            alive[i] = true;
            pq.push({cur[i], (int)i, 0});
        }
    }

    while (!pq.empty()) {
        Node top = pq.top();
        pq.pop();
        fout << top.val << '\n';

        int f = top.file;
        size_t nextLine = top.lineno + 1;
        if (getline(in[f], cur[f])) {
            pq.push({cur[f], f, nextLine});
        } else {
            alive[f] = false;
        }
    }
}

int main(int argc, char* argv[]) {
    try {
        if (argc < 3) {
            cerr << "usage: " << argv[0] << " <input> <output> [chunkLines=100000]\n";
            return 1;
        }
        string inFile = argv[1], outFile = argv[2];
        size_t chunkLines = argc > 3 ? (size_t)atoll(argv[3]) : 100000;
        if (chunkLines == 0) chunkLines = 1000;

        createSortedChunks(inFile, chunkLines);
        if (tmpFiles.empty()) {           // 空输入，生成空输出
            ofstream fout(outFile);
            return 0;
        }
        kWayMerge(outFile);
        for (const auto& fn : tmpFiles) remove(fn.c_str());  // 清理临时文件
        cout << "done: " << inFile << " -> " << outFile
             << " (chunks=" << tmpFiles.size() << ")\n";
    } catch (const exception& e) {
        cerr << "error: " << e.what() << '\n';
        return 1;
    }
    return 0;
}
