#!/usr/bin/perl
# Escreve os textos de licenca das bibliotecas Rust que vao no launcher e no
# instalador. Uso: licencas.pl <arquivo de saida>  (com o cargo no PATH)
use strict; use warnings; use JSON::PP;
my $out = shift or die "uso: licencas.pl <saida>\n";
my $target = 'i686-pc-windows-gnu';
my (%used, %text, %who, @apache);
for my $program (qw(toca-launcher toca-setup)) {
    open my $tree, '-|', "cargo tree --offline --target $target -p $program -e normal --prefix none --format '{p}'" or die $!;
    while (<$tree>) { $used{"$1 $2"} = 1 if /^(\S+) v(\S+)/ }
    close $tree or die "cargo tree falhou\n";
}
open my $in, '-|', "cargo metadata --offline --format-version 1 --filter-platform $target" or die $!;
my $all = decode_json(do { local $/; <$in> });
close $in or die "cargo metadata falhou\n";
my %own = map { $_ => 1 } @{ $all->{workspace_members} };
for my $p (sort { $a->{name} cmp $b->{name} || $a->{version} cmp $b->{version} } @{ $all->{packages} }) {
    my $name = "$p->{name} $p->{version}";
    next if !$used{$name} || $own{ $p->{id} };
    my $license = $p->{license} // die "$name: sem licenca declarada\n";
    (my $dir = $p->{manifest_path}) =~ s{[\\/][^\\/]+$}{};
    opendir my $d, $dir or die "$dir: $!";
    # As da pessoa usuaria sao MIT, Apache-2.0, BSD, ISC, Zlib ou Unicode; a GPL e so uma alternativa.
    my @files = grep { /^(licen[sc]e|copying|copyright|notice|unlicense)/i && !/apache|gpl/i } sort readdir $d;
    my $texts = 0;
    for my $file (@files) {
        open my $f, '<:raw', "$dir/$file" or die "$dir/$file: $!";
        my $t = do { local $/; <$f> };
        $t =~ s/\r//g; $t =~ s/[ \t]+$//mg; $t =~ s/^\n+|\n+$//g;
        next if substr($t, 0, 200) =~ /Apache License\s+Version 2\.0, January 2004/; # so a Apache
        push @{ $who{$t} }, $name unless grep { $_ eq $name } @{ $who{$t} // [] };
        $texts++;
    }
    next if $texts;
    die "$name ($license): falta o texto da licenca\n" unless $license =~ /Apache-2\.0/;
    push @apache, "$name ($p->{repository})";
}
open my $o, '>:raw', $out or die "$out: $!";
my $line = '=' x 72;
print $o "Bibliotecas Rust usadas no launcher e no instalador, com suas licencas.\n",
    "Rust libraries used in the launcher and the installer, with their licences.\n\n",
    "Tambem a biblioteca padrao do Rust / also the Rust standard library:\n",
    "MIT OR Apache-2.0, https://github.com/rust-lang/rust\n\n$line\n",
    "Apache-2.0 (texto em / text in LICENSE-APACHE)\n\n", map({ "  $_\n" } @apache);
for my $t (sort { $who{$a}[0] cmp $who{$b}[0] } keys %who) {
    print $o "\n$line\n", join(', ', @{ $who{$t} }), "\n\n$t\n";
}
close $o or die $!;
printf "%d bibliotecas, %d textos\n", scalar(@apache) + keys %{ { map { $_ => 1 } map { @$_ } values %who } }, scalar keys %who;
