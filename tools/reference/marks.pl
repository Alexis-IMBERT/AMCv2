# Note un projet avec AMC-note.pl et écrit ce qu'il a lu et calculé.
#
# Usage : marks.pl AMC-note.pl DOSSIER_DATA [options de AMC-note.pl] > projet.json
#
# Le dossier `data` est copié : l'original n'est pas modifié. Il ne doit contenir
# aucune donnée personnelle, puisque le résultat est publié avec les tests.
use strict;
use warnings;
use DBI;
use File::Temp qw(tempdir);
use JSON::PP;

my ( $note, $source, @options ) = @ARGV;
my $work = tempdir( CLEANUP => 1 );
system( 'cp', '-r', $source, "$work/data" ) == 0 or die "copie impossible";

# Colonnes utiles à la notation, par table.
my @inputs = (
    [ layout  => variables => 'name,value' ],
    [ layout  => box       => 'student,page,role,question,answer,char' ],
    [ capture => page      => 'student,page,copy,timestamp_auto,timestamp_manual' ],
    [ capture => zone      => 'student,page,copy,type,id_a,id_b,total,black,manual' ],
    [ scoring => title     => 'question,title' ],
    [ scoring => default   => 'type,strategy' ],
    [ scoring => main      => 'student,strategy' ],
    [ scoring => question  => 'student,question,type,indicative,strategy' ],
    [ scoring => answer    => 'student,question,answer,correct,strategy' ],
    [ scoring => alias     => 'student,see' ],
    [ scoring => external  => 'student,copy,question,score' ],
);
my @outputs = (
    [ scoring => score     => 'student,copy,question,score,max,why' ],
    [ scoring => mark      => 'student,copy,total,max,mark' ],
    [ scoring => code      => 'student,copy,code,value,direct' ],
    [ scoring => variables => 'name,value' ],
);
my %filter = (
    capture_zone      => 'WHERE type=4',
    layout_box        => 'WHERE role=1',
    layout_variables  => "WHERE name IN ('build:multi','build:codedigit')",
    scoring_variables => "WHERE name<>'version'",
);

sub tables {
    my %tables;
    for (@_) {
        my ( $module, $name, $columns ) = @$_;
        my $db = DBI->connect( "dbi:SQLite:$work/data/$module.sqlite",
            '', '', { RaiseError => 1, sqlite_unicode => 1 } );
        my $table = "${module}_$name";
        # `quote` garde le type des valeurs, que JSON::PP pourrait perdre.
        my $quoted = join ',', map { "quote($_)" } split /,/, $columns;
        my $filter = $filter{$table} // '';
        my $rows = $db->selectall_arrayref("SELECT $quoted FROM $table $filter ORDER BY $columns");
        $tables{$table} = { columns => $columns, rows => [ map { join ',', @$_ } @$rows ] }
          if @$rows;
    }
    return \%tables;
}

my $input = tables(@inputs);
system( $^X, $note, '--data', "$work/data", @options ) == 0 or die "AMC-note.pl a échoué";
print JSON::PP->new->canonical->indent->indent_length(1)->encode(
    { options => \@options, input => $input, expected => tables(@outputs) } );
