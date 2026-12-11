# Mobile の一時削除について

Kotlin Multiplatform (KMP) / Android の Mobile 実装は Issue #498 で一時削除した。
Desktop / Web / Host の開発に集中するため、ビルド設定と CI route も同時に外している。

実装は git 履歴に残っている。再開するときは削除コミットの親から旧 Mobile ディレクトリを
復元する（`git log` で削除コミットを確認できる）。この文書は、復元するまでの背景メモとして
置いている。
